//! `<geometry>`: a buffer geometry for each type of primitive in a mesh.

use std::rc::Rc;

use super::{at, child, error, first, floats, int_attribute, ints, key, reference, strings};
use crate::core::{BufferAttribute, BufferGeometry};
use crate::error::Error;
use crate::extras::shape_utils;
use crate::loaders::ordered_map::OrderedMap;
use crate::loaders::xml::XmlElement;
use crate::math::{Color, ColorSpace, Triangle, Vector2, Vector3};

/// The most components a vertex's data may have: a matrix.
const MAX_STRIDE: f64 = 16.0;
/// The most `<input>`s' offsets go up to, well past any real file's.
const MAX_OFFSET: f64 = 65535.0;

/// A `<source>`: numbers, or names.
pub(super) struct Source {
    pub array: Vec<f64>,
    pub names: Vec<String>,
    /// NaN if the accessor has none.
    pub stride: f64,
}

impl Source {
    /// `parseSource( xml )`.
    pub fn parse(element: &XmlElement) -> Self {
        let mut source = Self {
            array: Vec::new(),
            names: Vec::new(),
            stride: 3.0,
        };
        for part in element.elements() {
            match &*part.name {
                "float_array" => source.array = floats(part),
                "Name_array" => source.names = strings(part),
                "technique_common" => {
                    if let Some(accessor) = child(part, "accessor") {
                        source.stride = int_attribute(accessor, "stride");
                    }
                }
                _ => {}
            }
        }
        source
    }

    /// How many numbers each vertex takes: none if the stride is not known.
    fn components(&self) -> Result<usize, Error> {
        if self.stride > MAX_STRIDE {
            return Err(error(format!("a source has a stride of {}", self.stride)));
        }
        Ok(self.stride as usize)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Lines,
    LineStrips,
    Triangles,
    Polygons,
    Polylist,
}

/// An `<input>` of a primitive or of a skin's weights.
pub(super) struct Input {
    pub source: String,
    pub offset: usize,
}

impl Input {
    pub fn parse(element: &XmlElement) -> Result<Self, Error> {
        let source = reference(element, "source")?;
        let offset = int_attribute(element, "offset");
        if !(0.0..=MAX_OFFSET).contains(&offset) {
            return Err(error("an <input> has no valid offset"));
        }
        Ok(Self {
            source,
            offset: offset as usize,
        })
    }
}

struct Primitive {
    kind: Kind,
    material: Option<String>,
    count: f64,
    inputs: OrderedMap<Input>,
    stride: usize,
    has_uv: bool,
    /// How many corners each polygon has.
    vcount: Option<Vec<f64>>,
    p: Option<Vec<f64>>,
}

impl Primitive {
    /// `parseGeometryPrimitive( xml )`.
    fn parse(element: &XmlElement, kind: Kind) -> Result<Self, Error> {
        let mut primitive = Self {
            kind,
            material: element.attribute("material").map(str::to_string),
            count: int_attribute(element, "count"),
            inputs: OrderedMap::default(),
            stride: 0,
            has_uv: false,
            vcount: None,
            p: None,
        };
        let mut polygons = Vec::new();
        for child in element.elements() {
            match &*child.name {
                "input" => {
                    let input = Input::parse(child)?;
                    let semantic = key(child, "semantic");
                    let set = int_attribute(child, "set");
                    primitive.stride = primitive.stride.max(input.offset + 1);
                    primitive.has_uv |= semantic == "TEXCOORD";
                    if set > 0.0 {
                        primitive.inputs.set(format!("{semantic}{set}"), input);
                    } else {
                        primitive.inputs.set(semantic, input);
                    }
                }
                "vcount" => primitive.vcount = Some(ints(child)),
                "p" if kind == Kind::Polygons => polygons.push(ints(child)),
                "p" => primitive.p = Some(ints(child)),
                _ => {}
            }
        }
        if kind == Kind::Polygons {
            // Each <p> is a polygon.
            let corners = polygons
                .iter()
                .map(|p| p.len() as f64 / primitive.stride as f64);
            primitive.vcount = Some(corners.collect());
            primitive.p = Some(polygons.concat());
        }
        Ok(primitive)
    }

    fn indices(&self) -> Result<&[f64], Error> {
        let p = self.p.as_deref();
        p.ok_or_else(|| error("a primitive has no <p>"))
    }

    /// How many vertices its group is said to have.
    fn vertex_count(&self) -> Result<f64, Error> {
        match self.kind {
            Kind::Lines | Kind::LineStrips => Ok(self.count * 2.0),
            Kind::Triangles => Ok(self.count * 3.0),
            Kind::Polygons | Kind::Polylist => {
                if self.count.is_nan() || self.count <= 0.0 {
                    return Ok(0.0);
                }
                let vcount = self.vcount.as_deref();
                let vcount = vcount.ok_or_else(|| error("a <polylist> has no <vcount>"))?;
                // three computes NaN, which is a draw count of zero.
                if self.count > vcount.len() as f64 {
                    return Ok(f64::NAN);
                }
                let polygons = vcount.iter().take(self.count as usize);
                Ok(polygons.map(|corners| (corners - 2.0) * 3.0).sum())
            }
        }
    }

    /// Where in `<p>` the corners of the triangles, or of the lines, are.
    /// `positions` has the contours of polygons of more than four corners.
    fn corners(&self, positions: Option<&Source>) -> Result<Vec<usize>, Error> {
        let indices = self.indices()?;
        let stride = self.stride;
        let Some(vcount) = &self.vcount else {
            return Ok((0..indices.len()).step_by(stride).collect());
        };
        let mut corners = Vec::new();
        let mut start = 0;
        for &count in vcount {
            let fits = count * stride as f64 <= (indices.len() - start) as f64;
            if !(count >= 0.0 && count.fract() == 0.0 && fits) {
                return Err(error("a polygon runs past the end of its <p>"));
            }
            let count = count as usize;
            let mut push = |corner: usize| corners.push(start + stride * corner);
            match count {
                0..=2 => {}
                3 => [0, 1, 2].into_iter().for_each(&mut push),
                4 => [0, 1, 3, 1, 2, 3].into_iter().for_each(&mut push),
                _ => {
                    let positions = positions.ok_or_else(|| error("a polygon has no positions"))?;
                    let offset = self.inputs.get("VERTEX").map_or(0, |input| input.offset);
                    let contour = (0..count).map(|corner| {
                        let index = indices[start + stride * corner + offset] * positions.stride;
                        // Vector3 defaults an absent component to zero.
                        let [x, y, z] = [0.0, 1.0, 2.0]
                            .map(|i| super::component(&positions.array, index + i).unwrap_or(0.0));
                        Vector3::new(x, y, z)
                    });
                    let contour: Vec<_> = contour.collect();
                    triangulate(&contour).into_iter().for_each(&mut push);
                }
            }
            start += stride * count;
        }
        Ok(corners)
    }

    /// `buildGeometryData()`: adds the values of `source` at each corner.
    fn read(
        &self,
        source: &Source,
        corners: &[usize],
        offset: usize,
        is_color: bool,
        out: &mut Vec<f64>,
    ) -> Result<(), Error> {
        let indices = self.indices()?;
        let stride = source.components()?;
        for &corner in corners {
            let index = at(indices, (corner + offset) as f64) * source.stride;
            if index.is_nan() {
                continue;
            }
            out.extend((0..stride).map(|i| at(&source.array, index + i as f64)));
            if is_color {
                convert_last_color(out, stride);
            }
        }
        Ok(())
    }
}

/// Takes the color just added from sRGB to the working space.
fn convert_last_color(out: &mut [f64], stride: usize) {
    let start = out.len() - stride;
    let [r, g, b] = first(&out[start..]);
    let mut color = Color::default();
    color.set_rgb(r, g, b, ColorSpace::Srgb);
    for (slot, value) in out[start..].iter_mut().zip([color.r, color.g, color.b]) {
        *slot = value;
    }
}

/// The corners of a polygon's triangles, seen along its largest axis.
fn triangulate(contour: &[Vector3]) -> Vec<usize> {
    let normal = Triangle::static_get_normal(&contour[0], &contour[1], &contour[2]);
    let [x, y, z] = normal.to_array().map(f64::abs);
    let project = |v: &Vector3| {
        if x > y && x > z {
            Vector2::new(v.y, v.z)
        } else if y > z {
            Vector2::new(v.x, v.z)
        } else {
            Vector2::new(v.x, v.y)
        }
    };
    let mut flat: Vec<_> = contour.iter().map(project).collect();
    let is_clock_wise = shape_utils::is_clock_wise(&flat);
    if is_clock_wise {
        flat.reverse();
    }
    let last = contour.len() - 1;
    let faces = shape_utils::triangulate_shape(&mut flat, &mut []);
    let corners = faces.into_iter().flat_map(|[a, b, c]| {
        if is_clock_wise {
            [last - a, last - c, last - b]
        } else {
            [a, b, c]
        }
    });
    corners.collect()
}

/// What a skin adds to its geometry: four of each for every vertex.
pub(super) struct SkinSources {
    pub indices: Source,
    pub weights: Source,
}

/// The geometry of one type of primitive.
#[derive(Clone)]
pub(super) struct Part {
    pub kind: Kind,
    pub geometry: Rc<BufferGeometry>,
    /// The symbols of its groups' materials.
    pub materials: Vec<String>,
}

/// A `<mesh>`.
pub(super) struct Mesh {
    sources: OrderedMap<Source>,
    /// The source of each semantic of `<vertices>`.
    vertices: OrderedMap<String>,
    primitives: Vec<Primitive>,
}

/// The values of an attribute, and how many each vertex has.
#[derive(Default)]
struct Values {
    array: Vec<f64>,
    stride: usize,
}

impl Mesh {
    /// `parseGeometry( xml )`, from the `<mesh>` down.
    pub fn parse(element: &XmlElement) -> Result<Self, Error> {
        let mut mesh = Self {
            sources: OrderedMap::default(),
            vertices: OrderedMap::default(),
            primitives: Vec::new(),
        };
        for child in element.elements() {
            let kind = match &*child.name {
                "source" => {
                    mesh.sources.set(key(child, "id"), Source::parse(child));
                    continue;
                }
                "vertices" => {
                    mesh.vertices = OrderedMap::default();
                    for input in child.elements() {
                        let source = reference(input, "source")?;
                        mesh.vertices.set(key(input, "semantic"), source);
                    }
                    continue;
                }
                "polygons" => Kind::Polygons,
                "lines" => Kind::Lines,
                "linestrips" => Kind::LineStrips,
                "polylist" => Kind::Polylist,
                "triangles" => Kind::Triangles,
                _ => continue,
            };
            mesh.primitives.push(Primitive::parse(child, kind)?);
        }
        Ok(mesh)
    }

    /// `buildGeometry( data )`: a part for each type, in the file's order.
    pub fn build(&self, skin: Option<&SkinSources>) -> Result<Vec<Part>, Error> {
        let mut kinds = Vec::new();
        for primitive in &self.primitives {
            if !kinds.contains(&primitive.kind) {
                kinds.push(primitive.kind);
            }
        }
        let parts = kinds.into_iter().map(|kind| {
            let primitives = self.primitives.iter().filter(|p| p.kind == kind);
            self.part(kind, &primitives.collect::<Vec<_>>(), skin)
        });
        parts.collect()
    }

    /// Adds a source to an attribute, and returns how many vertices that was.
    fn read(
        &self,
        (primitive, corners): (&Primitive, &[usize]),
        id: &str,
        offset: usize,
        is_color: bool,
        values: &mut Values,
    ) -> Result<usize, Error> {
        let source = self.sources.get(id);
        let source = source.ok_or_else(|| error(format!("there is no source \"{id}\"")))?;
        let before = values.array.len();
        primitive.read(source, corners, offset, is_color, &mut values.array)?;
        values.stride = source.components()?;
        let added = values.array.len() - before;
        Ok(added.checked_div(values.stride).unwrap_or(0))
    }

    /// `buildGeometryType( primitives, sources, vertices )`.
    fn part(
        &self,
        kind: Kind,
        primitives: &[&Primitive],
        skin: Option<&SkinSources>,
    ) -> Result<Part, Error> {
        const POSITION: usize = 0;
        const NORMAL: usize = 1;
        const COLOR: usize = 2;
        const UV: usize = 3;
        const UV1: usize = 4;
        const NAMES: [&str; 5] = ["position", "normal", "color", "uv", "uv1"];
        let mut values: [Values; NAMES.len()] = Default::default();
        let (mut skin_index, mut skin_weight) = (Vec::new(), Vec::new());

        let with_uv = primitives.iter().filter(|p| p.has_uv).count();
        let is_missing_uvs = with_uv > 0 && with_uv < primitives.len();
        let mut geometry = BufferGeometry::new();
        let mut materials = Vec::new();
        let mut start = 0.0;
        for (i, primitive) in primitives.iter().enumerate() {
            let count = primitive.vertex_count()?;
            geometry.add_group(start as usize, count as usize, i);
            start += count;
            let material = primitive.material.as_ref();
            materials.extend(material.filter(|name| !name.is_empty()).cloned());

            if primitive.inputs.get("VERTEX").is_none() {
                return Err(error("a primitive has no VERTEX input"));
            }
            let positions = self.vertices.get("POSITION");
            let positions = positions.and_then(|id| self.sources.get(id));
            let corners = primitive.corners(positions)?;
            let polygons = (*primitive, &corners[..]);
            for (name, input) in primitive.inputs.for_in() {
                let offset = input.offset;
                let slot = match name {
                    "NORMAL" => NORMAL,
                    "COLOR" => COLOR,
                    "TEXCOORD" => UV,
                    "TEXCOORD1" => UV1,
                    "VERTEX" => {
                        for (semantic, id) in self.vertices.for_in() {
                            let slot = match semantic {
                                "POSITION" => POSITION,
                                "NORMAL" => NORMAL,
                                "COLOR" => COLOR,
                                "TEXCOORD" => UV,
                                _ => continue,
                            };
                            let added =
                                self.read(polygons, id, offset, slot == COLOR, &mut values[slot])?;
                            if slot != POSITION {
                                continue;
                            }
                            if let Some(skin) = skin {
                                let SkinSources { indices, weights } = skin;
                                primitive.read(
                                    indices,
                                    &corners,
                                    offset,
                                    false,
                                    &mut skin_index,
                                )?;
                                primitive.read(
                                    weights,
                                    &corners,
                                    offset,
                                    false,
                                    &mut skin_weight,
                                )?;
                            }
                            if is_missing_uvs && !primitive.has_uv {
                                // See #3803.
                                let uvs = &mut values[UV].array;
                                uvs.resize(uvs.len() + 2 * added, 0.0);
                            }
                        }
                        continue;
                    }
                    _ => continue,
                };
                let is_color = slot == COLOR;
                self.read(polygons, &input.source, offset, is_color, &mut values[slot])?;
            }
        }

        let mut set = |name: &'static str, array: Vec<f64>, stride: usize| {
            if !array.is_empty() {
                let array: Vec<f32> = array.into_iter().map(|v| v as f32).collect();
                geometry.set_attribute(name, BufferAttribute::new(array, stride));
            }
        };
        for (name, Values { array, stride }) in NAMES.into_iter().zip(values) {
            set(name, array, stride);
        }
        set("skinIndex", skin_index, super::skin::BONE_LIMIT);
        set("skinWeight", skin_weight, super::skin::BONE_LIMIT);
        Ok(Part {
            kind,
            geometry: Rc::new(geometry),
            materials,
        })
    }
}
