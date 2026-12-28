//! Port of `three.js/src/loaders/LoaderUtils.js`: the two URL helpers, as
//! free functions.

/// `LoaderUtils.extractUrlBase( url )`: everything through the last `/`, or
/// `./` when there is none.
pub fn extract_url_base(url: &str) -> &str {
    url.rfind('/').map_or("./", |index| &url[..=index])
}

/// `LoaderUtils.resolveURL( url, path )`: `url` against the base `path`.
///
/// Absolute (`http:`, `https:`, `//`), `data:` and `blob:` URLs come back
/// unchanged, a host-relative URL keeps only the origin of an HTTP `path`, and
/// anything else is `path + url`.
pub fn resolve_url(url: &str, path: &str) -> String {
    if url.is_empty() {
        return String::new();
    }

    let origin = if url.starts_with('/') {
        http_origin(path)
    } else {
        None
    };
    let path = origin.unwrap_or(path);

    if ignores_base(url) {
        return url.to_string();
    }
    format!("{path}{url}")
}

/// Whether [`resolve_url`] returns `url` as it is, whatever the base.
pub(super) fn ignores_base(url: &str) -> bool {
    is_absolute(url) || is_data_uri(url) || is_blob_url(url)
}

/// `/(^https?:\/\/[^\/]+).*/i`'s first group.
fn http_origin(path: &str) -> Option<&str> {
    let scheme = ["http://", "https://"]
        .into_iter()
        .find_map(|scheme| strip_prefix_ignore_case(path, scheme).map(|_| scheme.len()))?;
    let host = path[scheme..].find('/').unwrap_or(path.len() - scheme);
    (host > 0).then(|| &path[..scheme + host])
}

/// `/^(https?:)?\/\//i`.
fn is_absolute(url: &str) -> bool {
    ["//", "http://", "https://"]
        .into_iter()
        .any(|prefix| strip_prefix_ignore_case(url, prefix).is_some())
}

/// `/^data:.*,.*$/i`.
fn is_data_uri(url: &str) -> bool {
    strip_prefix_ignore_case(url, "data:")
        .is_some_and(|rest| rest.contains(',') && !has_line_terminator(rest))
}

/// `/^blob:.*$/i`.
fn is_blob_url(url: &str) -> bool {
    strip_prefix_ignore_case(url, "blob:").is_some_and(|rest| !has_line_terminator(rest))
}

/// Whether a JavaScript regex `.` would stop somewhere in `text`.
fn has_line_terminator(text: &str) -> bool {
    text.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
}

/// `str::strip_prefix` for an ASCII prefix, ignoring ASCII case.
pub(super) fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}
