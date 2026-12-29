//! Port of `three.js/examples/jsm/loaders/OBJLoader.js` — the Wavefront OBJ
//! format: faces, lines and points, with the materials of an
//! [`MtlLoader`](super::MtlLoader) library or default ones.
//!
//! Upstream's quirks are kept:
//!
//! - every face vertex is its own vertex — the geometry is never indexed;
//! - a face whose first vertex has no normal index gets the face normal on all
//!   three corners, one whose first vertex has no uv index gets `( 0, 0 )`
//!   placeholders, and the `uv` attribute exists only once some face had uv
//!   indices;
//! - `parseFloat` / `parseInt` read the longest numeric prefix of a token and
//!   anything they cannot read, or an index that falls outside the arrays, is
//!   NaN in the attribute — `undefined` in a JS array becomes NaN in a
//!   `Float32BufferAttribute`;
//! - an object is `Points` if it has a `p` and `LineSegments` if it has an
//!   `l`, whichever came last, and its other elements' vertices go with it;
//! - an `l` polyline's vertices are drawn as separate pairs;
//! - a file with vertices and no elements is a `Points` cloud;
//! - default materials are `MeshPhongMaterial`, `LineBasicMaterial` or
//!   `PointsMaterial` with `flatShading` from `s 0` / `s off` and
//!   `vertexColors` when the vertices carried colours. They are kept by name,
//!   smoothing and colours but not by type, so a mesh after a line with the
//!   same three has the line's material.
//!
//! Differences:
//!
//! - materials three shares between objects are equal copies here, as a
//!   material is part of its object;
//! - `usemap` and unexpected lines are skipped without a `console.warn`;
//! - `load()` is synchronous. Use [`ConfigureLoader::configured`] on
//!   [`ObjLoader`] or set loader options directly on [`ObjMaterialsLoader`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use super::js_text::{is_js_whitespace, parse_float, parse_int, split_whitespace_runs, trim};
use super::loader::{decode_text, impl_loader, LoaderBase, ParseFailure};
use super::{ConfigureLoader, MaterialCreator};
use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::error::Error;
use crate::materials::{MaterialKind, MeshBasicNodeMaterial};
use crate::math::{Color, ColorSpace, Vector3};
use crate::objects::{Group, LineSegments, Mesh, Points};

/// `OBJLoader.parse()`'s return value: the `Group` and what three hangs on it.
pub struct Obj {
    /// The `Group` holding one `Mesh`, `LineSegments` or `Points` per object
    /// (`o` / `g`) that had elements.
    pub group: ObjectRef,
    /// `container.materialLibraries`: every `mtllib` reference, in order.
    pub material_libraries: Vec<String>,
}

/// `new OBJLoader()`.
#[derive(Debug, Clone, Default)]
pub struct ObjLoader;

/// An `OBJLoader` with a material library, from [`ObjLoader::set_materials`].
#[derive(Clone)]
pub struct ObjMaterialsLoader {
    base: LoaderBase,
    /// `loader.materials`. `create()` caches in it, as it does upstream.
    materials: RefCell<MaterialCreator>,
}

/// `geometry.type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Primitive {
    Mesh,
    Line,
    Points,
}

/// A `startMaterial()` record.
#[derive(Debug, Clone)]
struct MaterialRecord {
    index: usize,
    name: String,
    smooth: bool,
    group_start: i64,
    group_end: i64,
    group_count: i64,
    inherited: bool,
}

impl MaterialRecord {
    /// `material.clone( index )`.
    fn clone_at(&self, index: usize) -> Self {
        Self {
            index,
            name: self.name.clone(),
            smooth: self.smooth,
            group_start: 0,
            group_end: -1,
            group_count: -1,
            inherited: false,
        }
    }
}

/// `state.object`.
#[derive(Debug)]
struct ObjectRecord {
    name: String,
    from_declaration: bool,
    vertices: Vec<f64>,
    normals: Vec<f64>,
    colors: Vec<f64>,
    uvs: Vec<f64>,
    has_uv_indices: bool,
    primitive: Primitive,
    materials: Vec<MaterialRecord>,
    smooth: bool,
}

impl ObjectRecord {
    fn new(name: &str, from_declaration: bool) -> Self {
        Self {
            name: name.to_string(),
            from_declaration,
            vertices: Vec::new(),
            normals: Vec::new(),
            colors: Vec::new(),
            uvs: Vec::new(),
            has_uv_indices: false,
            primitive: Primitive::Mesh,
            materials: Vec::new(),
            smooth: true,
        }
    }

    /// `currentMaterial()`.
    fn current_material(&self) -> Option<&MaterialRecord> {
        self.materials.last()
    }

    /// `startMaterial( name, libraries )`.
    fn start_material(&mut self, name: &str) {
        let previous = self.finalize(false);

        // New usemtl declaration overwrites an inherited material, except if
        // faces were declared after the material, then it must be preserved
        // for proper MultiMaterial continuation.
        // The new material still continues from the one it overwrites.
        if let Some(previous) = &previous {
            if previous.inherited || previous.group_count <= 0 {
                self.materials.remove(previous.index);
            }
        }

        let material = MaterialRecord {
            index: self.materials.len(),
            name: name.to_string(),
            smooth: previous
                .as_ref()
                .map_or(self.smooth, |previous| previous.smooth),
            group_start: previous.as_ref().map_or(0, |previous| previous.group_end),
            group_end: -1,
            group_count: -1,
            inherited: false,
        };
        self.materials.push(material);
    }

    /// `_finalize( end )`: closes the open material's group and returns it as
    /// it was when closed.
    fn finalize(&mut self, end: bool) -> Option<MaterialRecord> {
        let vertex_count = (self.vertices.len() / 3) as i64;
        let last = self.materials.last_mut().map(|last| {
            if last.group_end == -1 {
                last.group_end = vertex_count;
                last.group_count = last.group_end - last.group_start;
                last.inherited = false;
            }
            last.clone()
        });

        // Ignore objects tail materials if no face declarations followed them
        // before a new o/g started.
        if end && self.materials.len() > 1 {
            self.materials.retain(|material| material.group_count > 0);
        }

        // Guarantee at least one empty material, this makes the creation later
        // more straight forward.
        if end && self.materials.is_empty() {
            self.materials.push(MaterialRecord {
                index: 0,
                name: String::new(),
                smooth: self.smooth,
                group_start: 0,
                group_end: -1,
                group_count: -1,
                inherited: false,
            });
        }

        last
    }
}

/// `ParserState()`.
struct ParserState {
    objects: Vec<ObjectRecord>,
    /// `state.vertices` etc.: the file's pools, indexed by the faces.
    vertices: Vec<f64>,
    normals: Vec<f64>,
    /// `undefined` placeholders are `None`.
    colors: Vec<Option<f64>>,
    uvs: Vec<f64>,
    material_libraries: Vec<String>,
}

/// `src[ i ]` for an index that may be NaN, negative or past the end, all of
/// which read `undefined` — NaN once it reaches a `Float32Array`.
fn at(src: &[f64], i: f64) -> f64 {
    if i.fract() == 0.0 && i >= 0.0 && (i as usize) < src.len() {
        src[i as usize]
    } else {
        f64::NAN
    }
}

impl ParserState {
    fn new() -> Self {
        let mut state = Self {
            objects: Vec::new(),
            vertices: Vec::new(),
            normals: Vec::new(),
            colors: Vec::new(),
            uvs: Vec::new(),
            material_libraries: Vec::new(),
        };
        state.start_object("", false);
        state
    }

    fn object(&mut self) -> &mut ObjectRecord {
        self.objects
            .last_mut()
            .expect("ParserState starts an object")
    }

    /// `startObject( name, fromDeclaration )`.
    fn start_object(&mut self, name: &str, from_declaration: bool) {
        // If the current object (initial from reset) is not from a g/o
        // declaration in the parsed file. We need to use it for the first
        // parsed g/o to keep things in sync.
        if let Some(object) = self.objects.last_mut() {
            if !object.from_declaration {
                object.name = name.to_string();
                object.from_declaration = from_declaration;
                return;
            }
        }

        let previous_material = self
            .objects
            .last()
            .and_then(|object| object.current_material().cloned());

        if let Some(object) = self.objects.last_mut() {
            object.finalize(true);
        }

        let mut object = ObjectRecord::new(name, from_declaration);

        // Inherit previous objects material.
        if let Some(previous) = previous_material.filter(|material| !material.name.is_empty()) {
            let mut declared = previous.clone_at(0);
            declared.inherited = true;
            object.materials.push(declared);
        }

        self.objects.push(object);
    }

    /// `finalize()`.
    fn finalize(&mut self) {
        if let Some(object) = self.objects.last_mut() {
            object.finalize(true);
        }
    }

    /// `parseVertexIndex` / `parseNormalIndex` (`stride` 3) and `parseUVIndex`
    /// (`stride` 2).
    fn parse_index(value: Option<&str>, len: usize, stride: usize) -> f64 {
        let index = value.map_or(f64::NAN, parse_int);
        let index = if index >= 0.0 {
            index - 1.0
        } else {
            index + (len / stride) as f64
        };
        index * stride as f64
    }

    /// One index of `addColor( a, b, c )`: only a defined colour is added.
    fn add_color(&mut self, i: f64) {
        let defined = |j: f64| {
            (j.fract() == 0.0 && j >= 0.0)
                .then(|| self.colors.get(j as usize).copied().flatten())
                .flatten()
        };
        if defined(i).is_some() {
            let rgb = [0.0, 1.0, 2.0].map(|k| defined(i + k).unwrap_or(f64::NAN));
            self.object().colors.extend(rgb);
        }
    }

    /// `addVertexPoint( a )` / `addVertexLine( a )`, returning the index.
    fn add_vertex(&mut self, value: &str) -> f64 {
        let i = Self::parse_index(Some(value), self.vertices.len(), 3);
        let vertex = [0.0, 1.0, 2.0].map(|k| at(&self.vertices, i + k));
        self.object().vertices.extend(vertex);
        i
    }

    /// `addPointGeometry( vertices )`.
    fn add_point_geometry(&mut self, vertices: &[&str]) {
        self.object().primitive = Primitive::Points;
        for value in vertices {
            let i = self.add_vertex(value);
            self.add_color(i);
        }
    }

    /// `addLineGeometry( vertices, uvs )`.
    fn add_line_geometry(&mut self, vertices: &[&str], uvs: &[Option<&str>]) {
        self.object().primitive = Primitive::Line;
        for value in vertices {
            self.add_vertex(value);
        }
        for value in uvs {
            let i = Self::parse_index(*value, self.uvs.len(), 2);
            let uv = [0.0, 1.0].map(|k| at(&self.uvs, i + k));
            self.object().uvs.extend(uv);
        }
    }

    /// `addFace( a, b, c, ua, ub, uc, na, nb, nc )`.
    fn add_face(&mut self, v: [&[&str]; 3]) {
        fn part<'a>(vertex: &[&'a str], i: usize) -> Option<&'a str> {
            vertex.get(i).copied()
        }
        let v_len = self.vertices.len();
        let ia = Self::parse_index(part(v[0], 0), v_len, 3);
        let ib = Self::parse_index(part(v[1], 0), v_len, 3);
        let ic = Self::parse_index(part(v[2], 0), v_len, 3);

        // `addVertex( ia, ib, ic )`.
        for i in [ia, ib, ic] {
            for k in 0..3 {
                let value = at(&self.vertices, i + k as f64);
                self.objects.last_mut().unwrap().vertices.push(value);
            }
        }
        for i in [ia, ib, ic] {
            self.add_color(i);
        }

        // normals
        if part(v[0], 2).is_some_and(|na| !na.is_empty()) {
            let n_len = self.normals.len();
            let ia = Self::parse_index(part(v[0], 2), n_len, 3);
            let ib = Self::parse_index(part(v[1], 2), n_len, 3);
            let ic = Self::parse_index(part(v[2], 2), n_len, 3);
            // `addNormal( ia, ib, ic )`.
            for i in [ia, ib, ic] {
                for k in 0..3 {
                    let value = at(&self.normals, i + k as f64);
                    self.object().normals.push(value);
                }
            }
        } else {
            // `addFaceNormal( ia, ib, ic )`: `( c - b ) × ( a - b )`,
            // normalized, on all three corners.
            let read = |i: f64| {
                Vector3::new(
                    at(&self.vertices, i),
                    at(&self.vertices, i + 1.0),
                    at(&self.vertices, i + 2.0),
                )
            };
            let (a, b, c) = (read(ia), read(ib), read(ic));
            let mut cb = c;
            cb.sub(&b);
            let mut ab = a;
            ab.sub(&b);
            cb.cross(&ab);
            // `normalize()` is `divideScalar( this.length() || 1 )`, and a NaN
            // length is falsy too — a face with a NaN or infinite corner keeps
            // its raw cross product. `Vector3::normalize` only special-cases 0.
            let length = cb.length();
            cb.divide_scalar(if length == 0.0 || length.is_nan() {
                1.0
            } else {
                length
            });
            for _ in 0..3 {
                self.object().normals.extend([cb.x, cb.y, cb.z]);
            }
        }

        // uvs
        if part(v[0], 1).is_some_and(|ua| !ua.is_empty()) {
            let uv_len = self.uvs.len();
            let ia = Self::parse_index(part(v[0], 1), uv_len, 2);
            let ib = Self::parse_index(part(v[1], 1), uv_len, 2);
            let ic = Self::parse_index(part(v[2], 1), uv_len, 2);
            // `addUV( ia, ib, ic )`.
            for i in [ia, ib, ic] {
                for k in 0..2 {
                    let value = at(&self.uvs, i + k as f64);
                    self.object().uvs.push(value);
                }
            }
            self.object().has_uv_indices = true;
        } else {
            // add placeholder values (for inconsistent face definitions)
            self.object().uvs.extend([0.0; 6]);
        }
    }
}

/// `/^[og]\s*(.+)?/` on a line, returning the name `( ' ' + result[ 0
/// ].slice( 1 ).trim() ).slice( 1 )` makes of it.
fn object_name(line: &str) -> Option<String> {
    let rest = line.strip_prefix(['o', 'g'])?;
    // `\s*` may cross line terminators, `.` may not: the match runs from the
    // letter through the whitespace after it to the next terminator, and
    // `result[ 0 ].slice( 1 )` is everything after the letter.
    let name_from = rest.len() - rest.trim_start_matches(is_js_whitespace).len();
    let matched = rest[name_from..]
        .find(['\n', '\r', '\u{2028}', '\u{2029}'])
        .map_or(rest, |end| &rest[..name_from + end]);
    Some(trim(matched).to_string())
}

/// The material of an object with no library: `new MeshPhongMaterial()`, `new
/// LineBasicMaterial()` or a `PointsMaterial` of one-pixel points.
fn default_material(primitive: Primitive) -> MeshBasicNodeMaterial {
    let white = Color::from_hex(0xffffff);
    match primitive {
        Primitive::Mesh => MeshBasicNodeMaterial::phong(white),
        Primitive::Line => MeshBasicNodeMaterial::line(white),
        Primitive::Points => {
            const POINT_SIZE: f64 = 1.0;
            points_material(POINT_SIZE)
        }
    }
}

/// `new PointsMaterial( { size, sizeAttenuation: false } )`.
fn points_material(size: f64) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::points();
    // `PointsMaterial`'s default; the node material alone is transparent.
    material.transparent = false;
    material.size = size;
    material.size_attenuation = false;
    material
}

/// "mtl etc. loaders probably can't create line materials correctly, copy
/// properties to a line material", and the same for points.
fn for_primitive(material: MeshBasicNodeMaterial, primitive: Primitive) -> MeshBasicNodeMaterial {
    const LIBRARY_POINT_SIZE: f64 = 10.0;
    let mut target = match primitive {
        Primitive::Line if material.kind != MaterialKind::Basic => {
            MeshBasicNodeMaterial::line(material.color)
        }
        Primitive::Points if material.kind != MaterialKind::Points => {
            let mut points = points_material(LIBRARY_POINT_SIZE);
            points.color = material.color;
            points.map = material.map.clone();
            points
        }
        _ => return material,
    };
    // `Material.prototype.copy.call( target, material )`
    target.name = material.name;
    target.blending = material.blending;
    target.side = material.side;
    target.shadow_side = material.shadow_side;
    target.vertex_colors = material.vertex_colors;
    target.opacity = material.opacity;
    target.transparent = material.transparent;
    target.blend_src = material.blend_src;
    target.blend_dst = material.blend_dst;
    target.blend_equation = material.blend_equation;
    target.blend_src_alpha = material.blend_src_alpha;
    target.blend_dst_alpha = material.blend_dst_alpha;
    target.blend_equation_alpha = material.blend_equation_alpha;
    target.blend_color = material.blend_color;
    target.blend_alpha = material.blend_alpha;
    target.depth_func = material.depth_func;
    target.depth_test = material.depth_test;
    target.depth_write = material.depth_write;
    target.stencil_write = material.stencil_write;
    target.stencil_write_mask = material.stencil_write_mask;
    target.stencil_func = material.stencil_func;
    target.stencil_ref = material.stencil_ref;
    target.stencil_func_mask = material.stencil_func_mask;
    target.stencil_fail = material.stencil_fail;
    target.stencil_z_fail = material.stencil_z_fail;
    target.stencil_z_pass = material.stencil_z_pass;
    target.clip_intersection = material.clip_intersection;
    target.clip_shadows = material.clip_shadows;
    target.color_write = material.color_write;
    target.polygon_offset = material.polygon_offset;
    target.polygon_offset_factor = material.polygon_offset_factor;
    target.polygon_offset_units = material.polygon_offset_units;
    target.dithering = material.dithering;
    target.alpha_test = material.alpha_test;
    target.alpha_hash = material.alpha_hash;
    target.alpha_to_coverage = material.alpha_to_coverage;
    target.premultiplied_alpha = material.premultiplied_alpha;
    target.force_single_pass = material.force_single_pass;
    target.allow_override = material.allow_override;
    target.visible = material.visible;
    target.tone_mapped = material.tone_mapped;
    target.user_data = material.user_data;
    target
}

impl ConfigureLoader for ObjLoader {
    type Output = Obj;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<Obj, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| {
            self.parse(&decode_text(bytes))
        })
    }
}

impl ObjLoader {
    /// `new OBJLoader()`.
    pub fn new() -> Self {
        Self
    }

    /// `loader.setMaterials( materials )`: what `usemtl` names stand for. It
    /// gives a loader to use in this one's place.
    pub fn set_materials(&self, materials: MaterialCreator) -> ObjMaterialsLoader {
        ObjMaterialsLoader {
            base: LoaderBase::default(),
            materials: RefCell::new(materials),
        }
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Obj, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( text )`.
    pub fn parse(&self, text: &str) -> Result<Obj, Error> {
        parse(text, None)
    }
}

impl_loader!(ObjMaterialsLoader);

impl ObjMaterialsLoader {
    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Obj, Error> {
        self.base
            .load_file(path.as_ref(), ParseFailure::GivenUrl, |_, bytes| {
                self.parse(&decode_text(bytes))
            })
    }

    /// `loader.parse( text )`.
    pub fn parse(&self, text: &str) -> Result<Obj, Error> {
        parse(text, Some(&self.materials))
    }
}

/// `loader.parse( text )`, with `loader.materials`.
fn parse(text: &str, library: Option<&RefCell<MaterialCreator>>) -> Result<Obj, Error> {
    let mut state = ParserState::new();

    // This is faster than String.split with regex that splits on both
    let text = text.replace("\r\n", "\n");
    // join lines separated by a line continuation character (\)
    let text = text.replace("\\\n", "");

    for line in text.split('\n') {
        let line = line.trim_start_matches(is_js_whitespace);
        let Some(line_first_char) = line.chars().next() else {
            continue;
        };

        // skip comments
        if line_first_char == '#' {
            continue;
        }

        if line_first_char == 'v' {
            let data = split_whitespace_runs(line);
            let float = |i: usize| data.get(i).map_or(f64::NAN, |s| parse_float(s));
            match data[0] {
                "v" => {
                    state.vertices.extend([float(1), float(2), float(3)]);
                    if data.len() >= 7 {
                        let mut color = Color::default();
                        color.set_rgb(float(4), float(5), float(6), ColorSpace::Srgb);
                        state
                            .colors
                            .extend([Some(color.r), Some(color.g), Some(color.b)]);
                    } else {
                        // if no colors are defined, add placeholders so
                        // color and vertex indices match
                        state.colors.extend([None; 3]);
                    }
                }
                "vn" => state.normals.extend([float(1), float(2), float(3)]),
                "vt" => state.uvs.extend([float(1), float(2)]),
                _ => {}
            }
        } else if line_first_char == 'f' {
            let line_data = trim(&line[1..]);
            let face_vertices: Vec<Vec<&str>> = split_whitespace_runs(line_data)
                .into_iter()
                .filter(|vertex| !vertex.is_empty())
                .map(|vertex| vertex.split('/').collect())
                .collect();

            // Draw an edge between the first vertex and all subsequent
            // vertices to form an n-gon
            for j in 1..face_vertices.len().saturating_sub(1) {
                state.add_face([&face_vertices[0], &face_vertices[j], &face_vertices[j + 1]]);
            }
        } else if line_first_char == 'l' {
            let parts: Vec<&str> = trim(&line[1..]).split(' ').collect();
            if line.contains('/') {
                let mut vertices = Vec::new();
                let mut uvs = Vec::new();
                for part in parts {
                    let mut indices = part.split('/');
                    vertices.extend(indices.next().filter(|vertex| !vertex.is_empty()));
                    let uv = indices.next();
                    if uv != Some("") {
                        uvs.push(uv);
                    }
                }
                state.add_line_geometry(&vertices, &uvs);
            } else {
                state.add_line_geometry(&parts, &[]);
            }
        } else if line_first_char == 'p' {
            let points: Vec<&str> = trim(&line[1..]).split(' ').collect();
            state.add_point_geometry(&points);
        } else if let Some(name) = object_name(line) {
            // o object_name
            // or
            // g group_name
            state.start_object(&name, true);
        } else if let Some(name) = line.strip_prefix("usemtl ") {
            // material
            state.object().start_material(trim(name));
        } else if let Some(library) = line.strip_prefix("mtllib ") {
            // mtl file
            state.material_libraries.push(trim(library).to_string());
        } else if line.starts_with("usemap ") {
            // the line is parsed but ignored since the loader assumes
            // textures are defined MTL files
        } else if line_first_char == 's' {
            let result: Vec<&str> = line.split(' ').collect();
            let smooth = match result.get(1) {
                Some(value) => {
                    let value = trim(value).to_lowercase();
                    value != "0" && value != "off"
                }
                // ZBrush can produce "s" lines #11707
                None => true,
            };
            let object = state.object();
            object.smooth = smooth;
            if let Some(material) = object.materials.last_mut() {
                material.smooth = smooth;
            }
        }
        // Anything else — `'\0'` included — is skipped, where three
        // `console.warn`s an unexpected line.
    }

    state.finalize();

    let container = Group::new();

    let f32s = |values: &[f64]| values.iter().map(|&v| v as f32).collect::<Vec<f32>>();

    let has_primitives = !(state.objects.len() == 1 && state.objects[0].vertices.is_empty());
    if !has_primitives {
        // if there is only the default parser state object with no geometry
        // data, interpret data as point cloud
        if !state.vertices.is_empty() {
            let mut material = default_material(Primitive::Points);
            let mut geometry = BufferGeometry::new();
            geometry.set_attribute("position", BufferAttribute::new(f32s(&state.vertices), 3));
            if state.colors[0].is_some() {
                let colors: Vec<f64> = state.colors.iter().map(|c| c.unwrap_or(f64::NAN)).collect();
                geometry.set_attribute("color", BufferAttribute::new(f32s(&colors), 3));
                material.vertex_colors = true;
            }
            container.add(&Points::new(Rc::new(geometry), material));
        }
        return Ok(Obj {
            group: container,
            material_libraries: state.material_libraries,
        });
    }

    // `state.materials`, by name, smoothing and vertex colours.
    let mut materials: HashMap<(String, bool, bool), MeshBasicNodeMaterial> = HashMap::new();

    for object in &state.objects {
        // Skip o/g line declarations that did not follow with any faces
        if object.vertices.is_empty() {
            continue;
        }

        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(f32s(&object.vertices), 3));
        if !object.normals.is_empty() {
            geometry.set_attribute("normal", BufferAttribute::new(f32s(&object.normals), 3));
        }
        let has_vertex_colors = !object.colors.is_empty();
        if has_vertex_colors {
            geometry.set_attribute("color", BufferAttribute::new(f32s(&object.colors), 3));
        }
        if object.has_uv_indices {
            geometry.set_attribute("uv", BufferAttribute::new(f32s(&object.uvs), 2));
        }

        // Create materials
        let mut created: Vec<MeshBasicNodeMaterial> = Vec::new();
        for source in &object.materials {
            created.push(if let Some(creator) = library {
                let material = creator.borrow_mut().create(&source.name)?;
                for_primitive(material, object.primitive)
            } else {
                materials
                    .entry((source.name.clone(), source.smooth, has_vertex_colors))
                    .or_insert_with(|| {
                        let mut material = default_material(object.primitive);
                        material.name = source.name.clone().into();
                        material.flat_shading = !source.smooth;
                        material.vertex_colors = has_vertex_colors;
                        material
                    })
                    .clone()
            });
        }

        // Create mesh
        if created.len() > 1 {
            for (mi, source) in object.materials.iter().enumerate() {
                geometry.add_group(
                    source.group_start.max(0) as usize,
                    source.group_count.max(0) as usize,
                    mi,
                );
            }
        }
        let geometry = Rc::new(geometry);
        let mesh = if created.len() > 1 {
            match object.primitive {
                Primitive::Mesh => Mesh::with_materials(geometry, created),
                Primitive::Line => LineSegments::with_materials(geometry, created),
                Primitive::Points => Points::with_materials(geometry, created),
            }
        } else {
            let material = created.remove(0);
            match object.primitive {
                Primitive::Mesh => Mesh::new(geometry, Some(material)),
                Primitive::Line => LineSegments::new(geometry, material),
                Primitive::Points => Points::new(geometry, material),
            }
        };
        mesh.borrow_mut().name = object.name.clone();
        container.add(&mesh);
    }

    Ok(Obj {
        group: container,
        material_libraries: state.material_libraries,
    })
}
