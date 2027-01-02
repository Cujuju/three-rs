//! The part of `DOMParser` the XML loaders lean on: a namespace-aware tree of
//! elements and text.
//!
//! Entities a document's own DTD declares are expanded; external ones, and
//! the rest of the DTD, are not read. Where a browser hands back a document
//! holding a `<parsererror>`, [`parse`] is an error.

use std::rc::Rc;

/// What stops a file that nests or expands without end, as Blink's
/// `kMaxXMLTreeDepth` does. Lower than its 5000: the loaders recurse.
const MAX_DEPTH: usize = 512;
/// The most text that entities may expand to over one document.
const MAX_ENTITY_EXPANSION: usize = 16 << 20;
/// The namespace of `xmlns` and of `xmlns:*`.
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";
/// The namespace `xml:` names without a declaration.
const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// An `Attr`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlAttribute {
    /// `attr.name`, prefix included.
    pub name: String,
    /// `attr.namespaceURI`; `None` without a prefix.
    pub namespace: Option<Rc<str>>,
    /// `attr.value`.
    pub value: String,
}

/// An `Element`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XmlElement {
    /// `element.nodeName`, prefix included.
    pub name: String,
    /// `element.namespaceURI`.
    pub namespace: Option<Rc<str>>,
    /// `element.attributes`.
    pub attributes: Vec<XmlAttribute>,
    /// `element.childNodes`, less comments and processing instructions.
    pub children: Vec<XmlNode>,
}

/// A child of an [`XmlElement`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XmlNode {
    /// An element.
    Element(Rc<XmlElement>),
    /// A run of text, or a CDATA section.
    Text(String),
}

/// `qualified`, less its prefix.
fn local_name(qualified: &str) -> &str {
    qualified
        .split_once(':')
        .map_or(qualified, |(_, local)| local)
}

impl XmlElement {
    /// `element.getAttribute( name )`.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        let attribute = self.attributes.iter().find(|a| a.name == name)?;
        Some(&attribute.value)
    }

    /// `element.getAttributeNS( namespace, localName )`.
    pub fn attribute_ns(&self, namespace: &str, name: &str) -> Option<&str> {
        let is_named = |a: &&XmlAttribute| {
            a.namespace.as_deref() == Some(namespace) && local_name(&a.name) == name
        };
        Some(&self.attributes.iter().find(is_named)?.value)
    }

    /// `element.localName`.
    pub fn local_name(&self) -> &str {
        local_name(&self.name)
    }

    /// `element.children`.
    pub fn elements(&self) -> impl Iterator<Item = &Rc<XmlElement>> {
        self.children.iter().filter_map(|node| match node {
            XmlNode::Element(element) => Some(element),
            XmlNode::Text(_) => None,
        })
    }

    /// `element.textContent`.
    pub fn text_content(&self) -> String {
        fn push(element: &XmlElement, text: &mut String) {
            for node in &element.children {
                match node {
                    XmlNode::Element(child) => push(child, text),
                    XmlNode::Text(run) => text.push_str(run),
                }
            }
        }
        let mut text = String::new();
        push(self, &mut text);
        text
    }

    /// The elements under this one, itself left out, in document order:
    /// `getElementsByTagName( '*' )`.
    pub fn descendants(&self) -> Vec<&Rc<XmlElement>> {
        fn push<'a>(element: &'a XmlElement, found: &mut Vec<&'a Rc<XmlElement>>) {
            for child in element.elements() {
                found.push(child);
                push(child, found);
            }
        }
        let mut found = Vec::new();
        push(self, &mut found);
        found
    }
}

/// The document type's `<!ENTITY name "value">` declarations.
type Entities = Vec<(String, String)>;

struct Parser<'a> {
    text: &'a str,
    /// The byte the next read starts at.
    at: usize,
    entities: Entities,
    /// Bytes entities have expanded to so far.
    expanded: usize,
}

/// An element whose end tag is still to come.
struct Open {
    element: XmlElement,
    /// The length of the namespace stack outside the element.
    outer_scope: usize,
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// Whether `c` can be in a name. Punctuation is ruled out and everything past
/// ASCII let in, which is looser than the grammar.
fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '-' | '.') || !c.is_ascii()
}

fn is_name_start(c: char) -> bool {
    is_name_char(c) && !c.is_ascii_digit() && !matches!(c, '-' | '.')
}

/// The document element of `text`.
pub(super) fn parse(text: &str) -> Result<Rc<XmlElement>, String> {
    // Line ends are normalised before anything is parsed.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut parser = Parser {
        text: &text,
        at: 0,
        entities: Entities::new(),
        expanded: 0,
    };
    parser
        .document()
        .map_err(|reason| format!("{reason}, at line {}", parser.line()))
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn line(&self) -> usize {
        self.text[..self.at].matches('\n').count() + 1
    }

    fn skip(&mut self, prefix: &str) -> bool {
        let is_next = self.rest().starts_with(prefix);
        if is_next {
            self.at += prefix.len();
        }
        is_next
    }

    fn skip_space(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start_matches(is_space).len();
    }

    /// What comes before `end`, which is skipped too.
    fn until(&mut self, end: &str, what: &str) -> Result<&'a str, String> {
        let rest = self.rest();
        let length = rest
            .find(end)
            .ok_or_else(|| format!("{what} does not end"))?;
        self.at += length + end.len();
        Ok(&rest[..length])
    }

    fn name(&mut self) -> Result<&'a str, String> {
        let rest = self.rest();
        let length = rest.find(|c| !is_name_char(c)).unwrap_or(rest.len());
        if !rest.starts_with(is_name_start) {
            return Err("A name is missing".into());
        }
        self.at += length;
        Ok(&rest[..length])
    }

    fn quoted(&mut self) -> Result<&'a str, String> {
        match self.rest().chars().next() {
            Some('"') => {
                self.at += 1;
                self.until("\"", "A quoted value")
            }
            Some('\'') => {
                self.at += 1;
                self.until("'", "A quoted value")
            }
            _ => Err("A quoted value is missing".into()),
        }
    }

    /// Comments, processing instructions and space.
    fn misc(&mut self) -> Result<(), String> {
        loop {
            self.skip_space();
            if self.skip("<!--") {
                self.until("-->", "A comment")?;
            } else if self.skip("<?") {
                self.until("?>", "A processing instruction")?;
            } else {
                return Ok(());
            }
        }
    }

    fn document(&mut self) -> Result<Rc<XmlElement>, String> {
        self.misc()?;
        if self.skip("<!DOCTYPE") {
            self.doctype()?;
            self.misc()?;
        }
        if !self.rest().starts_with('<') {
            return Err("The document element is missing".into());
        }
        let root = self.tree()?;
        self.misc()?;
        if self.rest().is_empty() {
            Ok(root)
        } else {
            Err("There is content after the document element".into())
        }
    }

    /// The rest of a `<!DOCTYPE`, keeping the entities it declares.
    fn doctype(&mut self) -> Result<(), String> {
        loop {
            let rest = self.rest();
            match rest.chars().next() {
                None => return Err("The document type does not end".into()),
                Some('>') => {
                    self.at += 1;
                    return Ok(());
                }
                Some('"' | '\'') => {
                    self.quoted()?;
                }
                Some('[') => {
                    self.at += 1;
                    self.internal_subset()?;
                }
                Some(c) => self.at += c.len_utf8(),
            }
        }
    }

    fn internal_subset(&mut self) -> Result<(), String> {
        loop {
            self.misc()?;
            if self.skip("]") {
                return Ok(());
            }
            if self.skip("<!ENTITY") {
                self.entity_declaration()?;
                continue;
            }
            // Another declaration: skipped, quoted `>` and `]` included.
            loop {
                match self.rest().chars().next() {
                    None => return Err("The document type does not end".into()),
                    Some('"' | '\'') => {
                        self.quoted()?;
                    }
                    Some(c) => {
                        self.at += c.len_utf8();
                        if matches!(c, '>' | ';') {
                            break;
                        }
                    }
                }
            }
        }
    }

    fn entity_declaration(&mut self) -> Result<(), String> {
        self.skip_space();
        // A parameter entity: of use only inside the DTD.
        let is_parameter = self.skip("%");
        self.skip_space();
        let name = self.name()?;
        self.skip_space();
        let is_internal = self.rest().starts_with(['"', '\'']);
        if is_internal {
            let value = self.quoted()?;
            // The first declaration of a name binds.
            if !is_parameter && !self.entities.iter().any(|(known, _)| known == name) {
                self.entities.push((name.into(), value.into()));
            }
        }
        while !self.skip(">") {
            match self.rest().chars().next() {
                None => return Err("An entity declaration does not end".into()),
                Some('"' | '\'') => {
                    self.quoted()?;
                }
                Some(c) => self.at += c.len_utf8(),
            }
        }
        Ok(())
    }

    /// `raw` with its references replaced. `expanding` holds the entities
    /// being expanded, none of which can refer to itself.
    fn expand(&mut self, raw: &str, expanding: &mut Vec<String>) -> Result<String, String> {
        let mut text = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some(start) = rest.find('&') {
            text.push_str(&rest[..start]);
            let (reference, after) = rest[start + 1..]
                .split_once(';')
                .ok_or("An entity reference does not end")?;
            rest = after;
            if let Some(code) = reference.strip_prefix('#') {
                let code = match code.strip_prefix('x') {
                    Some(hex) => u32::from_str_radix(hex, 16),
                    None => code.parse(),
                };
                let c = code.ok().and_then(char::from_u32).filter(|&c| c != '\0');
                text.push(c.ok_or("A character reference names no character")?);
                continue;
            }
            text.push_str(match reference {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                _ => {
                    let found = self.entities.iter().find(|(name, _)| name == reference);
                    let value = found
                        .ok_or_else(|| format!("The entity {reference} is not declared"))?
                        .1
                        .clone();
                    if expanding.iter().any(|name| name == reference) {
                        return Err(format!("The entity {reference} refers to itself"));
                    }
                    self.expanded += value.len();
                    if self.expanded > MAX_ENTITY_EXPANSION {
                        return Err("The entities expand to too much text".into());
                    }
                    expanding.push(reference.into());
                    let value = self.expand(&value, expanding)?;
                    expanding.pop();
                    text.push_str(&value);
                    continue;
                }
            });
        }
        text.push_str(rest);
        Ok(text)
    }

    /// The attributes of a start tag, and whether the tag ends the element.
    fn attributes(&mut self) -> Result<(Vec<XmlAttribute>, bool), String> {
        let mut attributes: Vec<XmlAttribute> = Vec::new();
        loop {
            let before = self.at;
            self.skip_space();
            if self.skip("/>") {
                return Ok((attributes, true));
            }
            if self.skip(">") {
                return Ok((attributes, false));
            }
            if self.at == before {
                return Err("A tag is malformed".into());
            }
            let name = self.name()?;
            self.skip_space();
            if !self.skip("=") {
                return Err(format!("The attribute {name} has no value"));
            }
            self.skip_space();
            let raw = self.quoted()?;
            if raw.contains('<') {
                return Err(format!("The attribute {name} holds a <"));
            }
            if attributes.iter().any(|a| a.name == name) {
                return Err(format!("The attribute {name} is repeated"));
            }
            let value = self.expand(&raw.replace(['\t', '\n'], " "), &mut Vec::new())?;
            attributes.push(XmlAttribute {
                name: name.into(),
                namespace: None,
                value,
            });
        }
    }

    /// The element at the cursor, with everything in it.
    fn tree(&mut self) -> Result<Rc<XmlElement>, String> {
        let mut open: Vec<Open> = Vec::new();
        // Prefix to namespace, innermost last; the default's prefix is empty.
        let mut scope: Vec<(String, Rc<str>)> = vec![("xml".into(), XML.into())];
        loop {
            let mut closed = None;
            if self.skip("<!--") {
                self.until("-->", "A comment")?;
            } else if self.skip("<![CDATA[") {
                let text = self.until("]]>", "A CDATA section")?;
                push_text(&mut open, text);
            } else if self.skip("<?") {
                self.until("?>", "A processing instruction")?;
            } else if self.skip("</") {
                let name = self.name()?;
                self.skip_space();
                if !self.skip(">") {
                    return Err("An end tag is malformed".into());
                }
                closed = open.pop();
                if closed.as_ref().is_none_or(|open| open.element.name != name) {
                    return Err(format!("The end tag {name} matches no start tag"));
                }
            } else if self.skip("<") {
                let name = self.name()?;
                let (mut attributes, is_empty) = self.attributes()?;
                let outer_scope = scope.len();
                for a in &attributes {
                    if a.name == "xmlns" {
                        scope.push((String::new(), a.value.as_str().into()));
                    } else if let Some(prefix) = a.name.strip_prefix("xmlns:") {
                        scope.push((prefix.into(), a.value.as_str().into()));
                    }
                }
                let namespace_of = |prefix: &str| {
                    let (_, uri) = scope.iter().rev().find(|(known, _)| known == prefix)?;
                    (!uri.is_empty()).then(|| Rc::clone(uri))
                };
                for a in &mut attributes {
                    a.namespace = match a.name.split_once(':') {
                        Some(("xmlns", _)) => Some(XMLNS.into()),
                        Some((prefix, _)) => namespace_of(prefix),
                        None if a.name == "xmlns" => Some(XMLNS.into()),
                        None => None,
                    };
                }
                let prefix = name.split_once(':').map_or("", |(prefix, _)| prefix);
                let started = Open {
                    element: XmlElement {
                        name: name.into(),
                        namespace: namespace_of(prefix),
                        attributes,
                        children: Vec::new(),
                    },
                    outer_scope,
                };
                if is_empty {
                    closed = Some(started);
                } else if open.len() == MAX_DEPTH {
                    return Err("The elements nest too deep".into());
                } else {
                    open.push(started);
                }
            } else {
                let rest = self.rest();
                if rest.is_empty() {
                    let name = open.last().map_or("", |open| &open.element.name);
                    return Err(format!("The element {name} does not end"));
                }
                let raw = &rest[..rest.find('<').unwrap_or(rest.len())];
                let text = self.expand(raw, &mut Vec::new())?;
                self.at += raw.len();
                push_text(&mut open, &text);
            }
            if let Some(Open {
                element,
                outer_scope,
            }) = closed
            {
                scope.truncate(outer_scope);
                let element = Rc::new(element);
                match open.last_mut() {
                    Some(parent) => parent.element.children.push(XmlNode::Element(element)),
                    None => return Ok(element),
                }
            }
        }
    }
}

/// Adds `text` to the innermost open element, joining the run before it.
fn push_text(open: &mut [Open], text: &str) {
    let Some(parent) = open.last_mut() else {
        return;
    };
    if let Some(XmlNode::Text(run)) = parent.element.children.last_mut() {
        run.push_str(text);
    } else if !text.is_empty() {
        parent.element.children.push(XmlNode::Text(text.into()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_elements_attributes_and_text() {
        let root = parse(
            "\u{feff}<?xml version=\"1.0\"?><!-- c --><a x='1&#x41;\n2'>t&amp;<b/>\r\n<![CDATA[<&]]></a> ",
        )
        .unwrap();
        assert_eq!(root.attribute("x"), Some("1A 2"));
        assert_eq!(root.elements().count(), 1);
        assert_eq!(root.text_content(), "t&\n<&");
    }

    #[test]
    fn resolves_namespaces_by_scope() {
        let root = parse("<p:a xmlns:p='P' xmlns='D' p:x='1' y='2'><b xmlns=''><c/></b><d/></p:a>")
            .unwrap();
        assert_eq!(root.namespace.as_deref(), Some("P"));
        assert_eq!(root.local_name(), "a");
        assert_eq!(root.attribute_ns("P", "x"), Some("1"));
        assert_eq!(root.attribute_ns("D", "y"), None);
        let attributes = root.attributes.iter().map(|a| a.namespace.as_deref());
        let p = Some("P");
        assert!(attributes.eq([Some(XMLNS), Some(XMLNS), p, None]));
        let namespaces: Vec<_> = root
            .descendants()
            .iter()
            .map(|e| (e.name.as_str(), e.namespace.as_deref()))
            .collect();
        assert_eq!(namespaces, [("b", None), ("c", None), ("d", Some("D"))]);
    }

    #[test]
    fn expands_the_entities_a_document_declares() {
        let root = parse(
            "<!DOCTYPE a PUBLIC \"-//X>\" 'u' [ <!ELEMENT a (#PCDATA)> <!ENTITY e \"[&f;]\"> \
             <!ENTITY f 'x'> <!ENTITY % p 'q'> <!ENTITY g SYSTEM 'h'> ]><a b='&e;'>&e;</a>",
        )
        .unwrap();
        assert_eq!(root.attribute("b"), Some("[x]"));
        assert_eq!(root.text_content(), "[x]");
    }

    #[test]
    fn rejects_what_is_not_well_formed() {
        let deep = "<a>".repeat(MAX_DEPTH + 1);
        let bomb = "<!DOCTYPE a [<!ENTITY a '&b;'><!ENTITY b '&a;'>]><a>&a;</a>";
        for text in [
            "",
            "text",
            "<a>",
            "<a></b>",
            "<a b></a>",
            "<a b=1/>",
            "<a b='1' b='2'/>",
            "<a b='1'c='2'/>",
            "<a b='<'/>",
            "<a/><b/>",
            "<a>&nope;</a>",
            "<a>& </a>",
            "<a>&#0;</a>",
            "<1/>",
            "<!DOCTYPE a [",
            &deep,
            bomb,
        ] {
            assert!(parse(text).is_err(), "{text:.40}");
        }
    }
}
