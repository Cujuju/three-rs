//! Port of `three.js/examples/jsm/loaders/GCodeLoader.js` — a 3D printer's
//! toolpath as line segments: extrusions in green, travel moves in red.
//!
//! `load()` is synchronous. Commands three ignores without a message (arcs
//! included) are ignored here too.

use super::loader::{decode_text, LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::path::Path;
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Color;
use crate::objects::{Group, LineSegments};

use super::js_text::parse_float;

/// `new GCodeLoader()`.
#[derive(Debug, Clone, Default)]
pub struct GCodeLoader {
    /// `loader.splitLayer`: one pair of `LineSegments` per layer rather than
    /// one for the whole print.
    pub split_layer: bool,
}

/// The machine position a move starts or ends at.
#[derive(Clone, Copy, Default)]
struct Position {
    x: f64,
    y: f64,
    z: f64,
    e: f64,
}

#[derive(Default)]
struct Layer {
    vertex: Vec<f32>,
    path_vertex: Vec<f32>,
    z: f64,
}

impl Layer {
    fn at(z: f64) -> Self {
        Self {
            z,
            ..Self::default()
        }
    }
}

/// The arguments of one command; a repeated letter keeps its last value.
#[derive(Default)]
struct Arguments {
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    e: Option<f64>,
}

impl Arguments {
    fn parse<'a>(tokens: impl Iterator<Item = &'a str>) -> Self {
        let mut args = Self::default();
        for token in tokens {
            let Some(letter) = token.chars().next() else {
                continue;
            };
            let slot = match letter {
                'x' | 'X' => &mut args.x,
                'y' | 'Y' => &mut args.y,
                'z' | 'Z' => &mut args.z,
                'e' | 'E' => &mut args.e,
                _ => continue,
            };
            *slot = Some(parse_float(&token[letter.len_utf8()..]));
        }
        args
    }
}

/// `data.replace( /;.+/g, '' )` on one line: `.` stops at a carriage return or
/// a Unicode line separator, and a `;` with nothing after it stays.
fn strip_comment(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(';') {
        let comment = &rest[at + 1..];
        let end = comment
            .find(['\r', '\u{2028}', '\u{2029}'])
            .unwrap_or(comment.len());
        out.push_str(&rest[..at + usize::from(end == 0)]);
        rest = &comment[end..];
    }
    out.push_str(rest);
    out
}

/// `parse()`'s loop over the commands.
fn read_layers(data: &str) -> Vec<Layer> {
    let mut state = Position::default();
    let mut relative = false;
    // `M82` / `M83`: the extruder's own mode, until the next `G90` / `G91`.
    let mut extrusion_relative: Option<bool> = None;
    let mut layers: Vec<Layer> = Vec::new();

    for line in data.split('\n') {
        let line = strip_comment(line);
        let mut tokens = line.split(' ');
        let command = tokens.next().unwrap_or("").to_uppercase();
        let args = Arguments::parse(tokens);

        match command.as_str() {
            // G0/G1 – Linear Movement
            "G0" | "G1" => {
                let step = |relative: bool, from: f64, to: Option<f64>| match to {
                    Some(to) if relative => from + to,
                    Some(to) => to,
                    None => from,
                };
                let next = Position {
                    x: step(relative, state.x, args.x),
                    y: step(relative, state.y, args.y),
                    z: step(relative, state.z, args.z),
                    e: step(extrusion_relative.unwrap_or(relative), state.e, args.e),
                };

                // Layer change detection is made by watching when we extrude
                // at a new Z position
                let delta = if relative { next.e } else { next.e - state.e };
                let extruding = delta > 0.0;
                if extruding && layers.last().is_none_or(|layer| layer.z != next.z) {
                    layers.push(Layer::at(next.z));
                }

                if layers.is_empty() {
                    layers.push(Layer::at(state.z));
                }
                let layer = layers.last_mut().expect("a layer was just pushed");
                let segment = if extruding {
                    &mut layer.vertex
                } else {
                    &mut layer.path_vertex
                };
                segment.extend(
                    [state, next]
                        .iter()
                        .flat_map(|p| [p.x, p.y, p.z].map(|v| v as f32)),
                );
                state = next;
            }
            // G90: Set to Absolute Positioning, G91: to Relative Positioning
            "G90" | "G91" => {
                relative = command == "G91";
                extrusion_relative = None;
            }
            // M82 / M83: put the E axis into absolute / relative mode
            // independent of the other axes
            "M82" | "M83" => extrusion_relative = Some(command == "M83"),
            // G92: Set Position
            "G92" => {
                state = Position {
                    x: args.x.unwrap_or(state.x),
                    y: args.y.unwrap_or(state.y),
                    z: args.z.unwrap_or(state.z),
                    e: args.e.unwrap_or(state.e),
                };
            }
            _ => {}
        }
    }
    layers
}

impl ConfigureLoader for GCodeLoader {
    type Output = ObjectRef;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<ObjectRef, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| {
            Ok(self.parse(&decode_text(bytes)))
        })
    }
}

impl GCodeLoader {
    /// `new GCodeLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<ObjectRef, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( data )`: a group named `gcode`, rotated so the printer's
    /// Z is up, holding an extruded and a travel `LineSegments` per layer.
    pub fn parse(&self, data: &str) -> ObjectRef {
        let layers = read_layers(data);

        let mut path_material = MeshBasicNodeMaterial::line(Color::from_hex(0xff0000));
        path_material.name = "path".into();
        let mut extruding_material = MeshBasicNodeMaterial::line(Color::from_hex(0x00ff00));
        extruding_material.name = "extruded".into();

        let object = Group::new();
        object.borrow_mut().name = "gcode".into();
        let add_object = |vertex: Vec<f32>, extruding: bool, i: usize| {
            let mut geometry = BufferGeometry::new();
            geometry.set_attribute("position", BufferAttribute::new(vertex, 3));
            let material = if extruding {
                &extruding_material
            } else {
                &path_material
            };
            let segments = LineSegments::new(Rc::new(geometry), material.clone());
            segments.borrow_mut().name = format!("layer{i}");
            object.add(&segments);
        };

        if self.split_layer {
            for (i, layer) in layers.into_iter().enumerate() {
                add_object(layer.vertex, true, i);
                add_object(layer.path_vertex, false, i);
            }
        } else {
            let count = layers.len();
            let (mut vertex, mut path_vertex) = (Vec::new(), Vec::new());
            for layer in layers {
                vertex.extend(layer.vertex);
                path_vertex.extend(layer.path_vertex);
            }
            add_object(vertex, true, count);
            add_object(path_vertex, false, count);
        }

        object
            .borrow_mut()
            .set_rotation(-std::f64::consts::FRAC_PI_2, 0.0, 0.0);
        object
    }
}

#[cfg(test)]
mod tests {
    use super::strip_comment;

    #[test]
    fn comments_end_where_the_regex_stops() {
        assert_eq!(strip_comment("G1 X1 ;to the right"), "G1 X1 ");
        assert_eq!(strip_comment("G1 X1;a;b\r"), "G1 X1\r");
        assert_eq!(strip_comment("G1 X1;"), "G1 X1;");
        assert_eq!(strip_comment("G1;\rX"), "G1;\rX");
        assert_eq!(strip_comment(";;"), "");
    }
}
