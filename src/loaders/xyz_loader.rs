//! Port of `three.js/examples/jsm/loaders/XYZLoader.js` — a point cloud as
//! one `x y z` or `x y z r g b` line per point, with `#` comments.
//!
//! A line with any other number of columns is skipped, as upstream. Colours
//! are 0–255 sRGB and come out in the working colour space. When only some
//! lines carry a colour, `color` is shorter than `position`; upstream does the
//! same.

use std::path::Path;

use super::js_text::{parse_float, split_whitespace_runs, trim};
use super::loader::{decode_text, impl_loader, LoaderBase, ParseFailure};
use crate::core::{BufferAttribute, BufferGeometry};
use crate::error::Error;
use crate::math::{Color, ColorSpace};

/// `new XYZLoader()`.
#[derive(Debug, Clone, Default)]
pub struct XyzLoader {
    base: LoaderBase,
}

impl_loader!(XyzLoader);

impl XyzLoader {
    /// `new XYZLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<BufferGeometry, Error> {
        self.base
            .load_file(path.as_ref(), ParseFailure::GivenUrl, |_, bytes| {
                Ok(self.parse(&decode_text(bytes)))
            })
    }

    /// `loader.parse( text )`.
    pub fn parse(&self, text: &str) -> BufferGeometry {
        /// The colour columns' full scale.
        const COLOR_MAX: f64 = 255.0;

        let mut vertices: Vec<f32> = Vec::new();
        let mut colors: Vec<f32> = Vec::new();

        for line in text.split('\n') {
            let line = trim(line);
            if line.starts_with('#') {
                continue; // skip comments
            }
            let values = split_whitespace_runs(line);
            if values.len() != 3 && values.len() != 6 {
                continue;
            }
            vertices.extend(values[..3].iter().map(|v| parse_float(v) as f32));
            if values.len() == 6 {
                let [r, g, b] = [3, 4, 5].map(|i| parse_float(values[i]) / COLOR_MAX);
                let mut color = Color::default();
                color.set_rgb(r, g, b, ColorSpace::Srgb);
                colors.extend([color.r as f32, color.g as f32, color.b as f32]);
            }
        }

        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
        if !colors.is_empty() {
            geometry.set_attribute("color", BufferAttribute::new(colors, 3));
        }
        geometry
    }
}
