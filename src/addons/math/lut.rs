//! Port of `three.js/examples/jsm/math/Lut.js`.

use crate::math::math_utils::clamp;
use crate::math::{js_round, Color, ColorSpace};

/// A color map: `( position, hex color )` stops, positions rising from 0 to 1.
type ColorMap = Vec<(f64, u32)>;

const RAINBOW: &str = "rainbow";

/// `ColorMapKeywords`.
fn color_map_keywords() -> Vec<(String, ColorMap)> {
    let maps: [(&str, [(f64, u32); 5]); 4] = [
        (
            RAINBOW,
            [
                (0.0, 0x0000FF),
                (0.2, 0x00FFFF),
                (0.5, 0x00FF00),
                (0.8, 0xFFFF00),
                (1.0, 0xFF0000),
            ],
        ),
        (
            "cooltowarm",
            [
                (0.0, 0x3C4EC2),
                (0.2, 0x9BBCFF),
                (0.5, 0xDCDCDC),
                (0.8, 0xF6A385),
                (1.0, 0xB40426),
            ],
        ),
        (
            "blackbody",
            [
                (0.0, 0x000000),
                (0.2, 0x780000),
                (0.5, 0xE63200),
                (0.8, 0xFFFF00),
                (1.0, 0xFFFFFF),
            ],
        ),
        (
            "grayscale",
            [
                (0.0, 0x000000),
                (0.2, 0x404040),
                (0.5, 0x7F7F80),
                (0.8, 0xBFBFBF),
                (1.0, 0xFFFFFF),
            ],
        ),
    ];
    maps.into_iter()
        .map(|(name, stops)| (name.to_string(), stops.to_vec()))
        .collect()
}

/// `Lut` — a lookup table that maps a range of values to colors.
///
/// three.js keeps the maps [`add_color_map`](Self::add_color_map) registers in
/// a module global. Here they belong to the `Lut`.
#[derive(Clone, Debug)]
pub struct Lut {
    /// `Lut.lut` — the sampled colors.
    pub lut: Vec<Color>,
    /// `Lut.n` — the number of steps.
    pub n: usize,
    /// `Lut.minV` — the value of the first color.
    pub min_v: f64,
    /// `Lut.maxV` — the value of the last color.
    pub max_v: f64,
    map: ColorMap,
    color_maps: Vec<(String, ColorMap)>,
}

impl Default for Lut {
    /// `new Lut()`: the rainbow in 32 steps.
    fn default() -> Self {
        const DEFAULT_COUNT: usize = 32;
        Self::new(RAINBOW, DEFAULT_COUNT)
    }
}

impl Lut {
    /// `new Lut( colormap, count )`. See
    /// [`set_color_map`](Self::set_color_map).
    pub fn new(color_map: &str, count: usize) -> Self {
        let mut lut = Self {
            lut: Vec::new(),
            n: 0,
            min_v: 0.0,
            max_v: 1.0,
            map: ColorMap::new(),
            color_maps: color_map_keywords(),
        };
        lut.set_color_map(color_map, count);
        lut
    }

    /// `Lut.setMin( min )`.
    pub fn set_min(&mut self, min: f64) -> &mut Self {
        self.min_v = min;
        self
    }

    /// `Lut.setMax( max )`.
    pub fn set_max(&mut self, max: f64) -> &mut Self {
        self.max_v = max;
        self
    }

    /// `Lut.setColorMap( colormap, count )` — `"rainbow"`, `"cooltowarm"`,
    /// `"blackbody"`, `"grayscale"` or a name given to
    /// [`add_color_map`](Self::add_color_map). Any other name is the rainbow.
    pub fn set_color_map(&mut self, color_map: &str, count: usize) -> &mut Self {
        self.map = self
            .stops(color_map)
            .or_else(|| self.stops(RAINBOW))
            .cloned()
            .unwrap_or_default();
        self.n = count;
        self.lut.clear();

        let (Some(&(_, first)), Some(&(_, last))) = (self.map.first(), self.map.last()) else {
            return self;
        };

        // sample at 0
        self.lut.push(Color::from_hex(first));

        // sample at 1/n, ..., (n-1)/n
        let step = 1.0 / count as f64;
        for i in 1..count {
            let alpha = i as f64 * step;
            for stops in self.map.windows(2) {
                let (min, max) = (stops[0], stops[1]);
                if alpha > min.0 && alpha <= max.0 {
                    self.lut.push(interpolate(min, max, alpha));
                }
            }
        }

        // sample at 1
        self.lut.push(Color::from_hex(last));
        self
    }

    fn stops(&self, name: &str) -> Option<&ColorMap> {
        self.color_maps
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, stops)| stops)
    }

    /// `Lut.copy( lut )`.
    pub fn copy(&mut self, lut: &Self) -> &mut Self {
        self.clone_from(lut);
        self
    }

    /// `Lut.getColor( alpha )` — the color for `alpha`, clamped to
    /// `min_v..=max_v`.
    ///
    /// `None` where three.js returns `undefined`: the range is empty, or the
    /// color map does not cover `0..=1`.
    pub fn get_color(&self, alpha: f64) -> Option<Color> {
        let alpha = clamp(alpha, self.min_v, self.max_v);
        let alpha = (alpha - self.min_v) / (self.max_v - self.min_v);
        if alpha.is_nan() {
            return None;
        }
        let color_position = js_round(alpha * self.n as f64) as usize;
        self.lut.get(color_position).copied()
    }

    /// `Lut.addColorMap( name, arrayOfColors )` — registers `( position, hex
    /// color )` stops for [`set_color_map`](Self::set_color_map), replacing
    /// any of the same name.
    pub fn add_color_map(&mut self, name: &str, stops: &[(f64, u32)]) -> &mut Self {
        self.color_maps.retain(|(key, _)| key != name);
        self.color_maps.push((name.to_string(), stops.to_vec()));
        self
    }

    /// `Lut.createCanvas()` — the map as an image 1 pixel wide and
    /// [`n`](Self::n) high, last color on top: RGBA bytes, for a
    /// [`DataTexture`](crate::textures::Texture) where three.js makes a canvas.
    pub fn create_canvas(&self) -> Vec<u8> {
        /// A canvas without alpha starts opaque black.
        const BLACK: [u8; 4] = [0, 0, 0, 255];
        let mut data = BLACK.repeat(self.n);
        self.update_canvas(&mut data);
        data
    }

    /// `Lut.updateCanvas( canvas )` — writes the map over the RGBA bytes of
    /// [`create_canvas`](Self::create_canvas). Pixels past the end of `data`
    /// are dropped.
    pub fn update_canvas(&self, data: &mut [u8]) {
        if self.n == 0 {
            return;
        }
        let mut pixels = data.as_chunks_mut::<4>().0.iter_mut();
        let step = 1.0 / self.n as f64;

        let mut i = 1.0;
        while i >= 0.0 {
            for stops in self.map.windows(2).rev() {
                let (min, max) = (stops[0], stops[1]);
                if i < max.0 && i >= min.0 {
                    let color = interpolate(min, max, i);
                    let Some(pixel) = pixels.next() else {
                        return;
                    };
                    // `as u8` clamps, as the canvas does
                    let byte = |channel: f64| js_round(channel * 255.0) as u8;
                    *pixel = [byte(color.r), byte(color.g), byte(color.b), 255];
                }
            }
            i -= step;
        }
    }
}

/// The color at `alpha` between two stops, mixed without color management.
fn interpolate(min: (f64, u32), max: (f64, u32), alpha: f64) -> Color {
    let mut min_color = Color::default();
    min_color.set_hex(min.1, ColorSpace::LinearSrgb);
    let mut max_color = Color::default();
    max_color.set_hex(max.1, ColorSpace::LinearSrgb);
    let mut color = Color::default();
    color.lerp_colors(&min_color, &max_color, (alpha - min.0) / (max.0 - min.0));
    color
}
