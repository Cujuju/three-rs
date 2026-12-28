//! Port of `three.js/examples/jsm/inspector/extensions/color-grading/`, the
//! Inspector's Color Grading tab, without its panel.
//!
//! [`ColorGrading`] is an ordered list of [`Module`]s, each a function of one
//! colour. [`generate_3d_lut_data`](ColorGrading::generate_3d_lut_data) runs a
//! lattice of colours through them into a table, which goes out as a `.cube`
//! file ([`export_cube_format`]) or straight onto a [`RenderPipeline`]
//! ([`toggle_scene_grading`](ColorGrading::toggle_scene_grading)). The table is
//! applied after tone mapping and the sRGB transfer, to display colours.
//!
//! Not ported: the panel (cards, wheels, curve editor, drag and drop), the PNG
//! strip export, `applyColorTransform()`, and the version 2 JSON file with its
//! file dialogs. `_applyLiveGrading()`'s other branch, a pipeline of its own
//! for a page that has none, needs `renderer.render` replaced and is left out:
//! the caller passes its pipeline.

mod lut_math;

pub use lut_math::{
    evaluate_spline, export_cube_format, hsv_to_rgb, lut_preset, rgb_to_hsv, sample_3d_lut,
    CurvePoint, Curves, GradingParams, Wheel, LUT_PRESETS,
};

use lut_math::clamp01;

use crate::materials::{render_output, ToneMapping};
use crate::nodes::display::lut_3d;
use crate::nodes::tsl::{float, texture_3d_sampled};
use crate::nodes::NodeRef;
use crate::renderer::{RenderPipeline, Renderer};
use crate::textures::{Data3DTexture, MinFilter, TextureFilter};

/// Which of the four `ColorWheelModule`s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelMode {
    /// Shadows: added, less to the brighter.
    Lift,
    /// Midtones: an exponent.
    GammaBal,
    /// Highlights: a factor.
    Gain,
    /// Added to every value alike.
    Offset,
}

/// One step of the pipeline: a `Module` subclass with its `params`.
#[derive(Debug, Clone, PartialEq)]
pub enum Module {
    /// Tone mapping and exposure, which the renderer applies before the table.
    /// It leaves the colour alone.
    Renderer {
        /// `toneMapping`.
        tone_mapping: ToneMapping,
        /// `exposure`.
        exposure: f64,
    },
    /// Red against blue, and green against magenta.
    WhiteBalance {
        /// -100 to 100.
        temperature: f64,
        /// -100 to 100.
        tint: f64,
    },
    /// A factor of two for each stop.
    Exposure {
        /// `exposure`.
        exposure: f64,
    },
    /// Added to every channel.
    Brightness {
        /// -1 to 1.
        brightness: f64,
    },
    /// A turn of the hue.
    Hue {
        /// Degrees.
        hue_shift: f64,
    },
    /// One of the four wheels.
    ColorWheel {
        /// Which.
        mode: WheelMode,
        /// Red.
        r: f64,
        /// Green.
        g: f64,
        /// Blue.
        b: f64,
        /// All three, the ring.
        y: f64,
    },
    /// The four curves.
    Curves(Curves),
    /// About a pivot.
    Contrast {
        /// 1 is neutral.
        contrast: f64,
        /// The value that stays.
        contrast_pivot: f64,
    },
    /// A factor on the saturation.
    Saturation {
        /// 1 is neutral.
        saturation: f64,
    },
    /// Saturation, more of it for the duller colours.
    Vibrance {
        /// -1 to 1.
        vibrance: f64,
    },
    /// A `.cube` table in the middle of the chain. No rows is the identity.
    ImportedCube {
        /// The side of the table.
        size: u32,
        /// Its rows, red fastest.
        data_lines: Vec<[f64; 3]>,
        /// How much of it is mixed in, 0 to 1.
        weight: f64,
    },
    /// The end of the chain. It leaves the colour alone.
    Output,
}

/// `rgbToHsv()` of a colour with its negatives cut off.
fn hsv(rgb: [f64; 3]) -> [f64; 3] {
    rgb_to_hsv(rgb.map(|c| c.max(0.0)))
}

impl Module {
    /// `module.applyPixel( r, g, b )`.
    pub fn apply_pixel(&self, rgb: [f64; 3]) -> [f64; 3] {
        let [r, g, b] = rgb;
        match self {
            Self::Renderer { .. } | Self::Output => rgb,
            Self::WhiteBalance { temperature, tint } => {
                if *temperature == 0.0 && *tint == 0.0 {
                    return rgb;
                }
                let temp = temperature / 100.0;
                let t = tint / 100.0;
                [r + temp * 0.1, g - t * 0.1, b - temp * 0.1]
            }
            Self::Exposure { exposure } => {
                if *exposure == 0.0 {
                    return rgb;
                }
                let factor = 2f64.powf(*exposure);
                rgb.map(|c| c * factor)
            }
            Self::Brightness { brightness } => rgb.map(|c| c + brightness),
            Self::Hue { hue_shift } => {
                if *hue_shift == 0.0 {
                    return rgb;
                }
                let [h, s, v] = hsv(rgb);
                let mut h = (h + hue_shift / 360.0) % 1.0;
                if h < 0.0 {
                    h += 1.0;
                }
                hsv_to_rgb([h, s, v])
            }
            Self::ColorWheel {
                mode,
                r: pr,
                g: pg,
                b: pb,
                y,
            } => {
                let wheel = [*pr, *pg, *pb];
                let each =
                    |f: &dyn Fn(f64, f64) -> f64| [0, 1, 2].map(|i: usize| f(rgb[i], wheel[i]));
                match mode {
                    WheelMode::Lift => each(&|c, p| c + (p + y) * (1.0 - clamp01(c))),
                    WheelMode::GammaBal => each(&|c, p| {
                        if c > 0.0 {
                            c.powf(2f64.powf(-(p + y)))
                        } else {
                            c
                        }
                    }),
                    WheelMode::Gain => each(&|c, p| c * (1.0 + p + y).max(0.0)),
                    WheelMode::Offset => each(&|c, p| c + p + y),
                }
            }
            Self::Curves(curves) => {
                let [r, g, b] = rgb.map(|c| evaluate_spline(clamp01(c), &curves.rgb));
                [
                    clamp01(evaluate_spline(r, &curves.red)),
                    clamp01(evaluate_spline(g, &curves.green)),
                    clamp01(evaluate_spline(b, &curves.blue)),
                ]
            }
            Self::Contrast {
                contrast,
                contrast_pivot,
            } => {
                if *contrast == 1.0 {
                    return rgb;
                }
                rgb.map(|c| contrast_pivot + (c - contrast_pivot) * contrast)
            }
            Self::Saturation { saturation } => {
                if *saturation == 1.0 {
                    return rgb;
                }
                let [h, s, v] = hsv(rgb);
                hsv_to_rgb([h, clamp01(s * saturation), clamp01(v)])
            }
            Self::Vibrance { vibrance } => {
                if *vibrance == 0.0 {
                    return rgb;
                }
                let [h, s, v] = hsv(rgb);
                let room = if *vibrance > 0.0 { 1.0 - s } else { s };
                let s = s + room * vibrance * 0.5;
                hsv_to_rgb([h, clamp01(s), clamp01(v)])
            }
            Self::ImportedCube {
                size,
                data_lines,
                weight,
            } => {
                if data_lines.is_empty() {
                    return rgb;
                }
                let table = sample_3d_lut(rgb, *size, data_lines);
                [0, 1, 2].map(|i| rgb[i] * (1.0 - weight) + table[i] * weight)
            }
        }
    }
}

/// A module in the pipeline, with its place in `modulesMap`.
#[derive(Debug, Clone, PartialEq)]
pub struct PipelineModule {
    /// Its key, such as `whiteBalance` or `gammaBal`.
    pub id: String,
    /// A disabled module is skipped.
    pub enabled: bool,
    /// What it does.
    pub module: Module,
}

/// `_originalPipelineSettings`.
struct OriginalPipelineSettings {
    output_node: Option<NodeRef>,
    output_color_transform: bool,
    renderer_tone_mapping: ToneMapping,
    renderer_exposure: f64,
}

/// The Color Grading extension; see the module docs.
///
/// Upstream keeps `modulesMap` and `pipelineOrder` apart so that a card can
/// exist outside the chain. Here `modules` is both: the modules in the order
/// they run. After changing it, call
/// [`set_needs_update`](Self::set_needs_update).
pub struct ColorGrading {
    /// The side of the table, 32 unless changed.
    pub lut_size: u32,
    /// `pipelineOrder` over `modulesMap`.
    pub modules: Vec<PipelineModule>,
    lut_texture: Option<Data3DTexture>,
    lut_needs_update: bool,
    original_pipeline_settings: Option<OriginalPipelineSettings>,
}

impl ColorGrading {
    /// `new ColorGrading()` then `init( inspector )`: the default pipeline, all
    /// neutral, with the renderer module holding `renderer`'s tone mapping and
    /// exposure.
    pub fn new(renderer: &Renderer) -> Self {
        Self::with_renderer_settings(renderer.tone_mapping, renderer.tone_mapping_exposure)
    }

    /// [`new`](Self::new) with the renderer's two settings given.
    pub fn with_renderer_settings(tone_mapping: ToneMapping, exposure: f64) -> Self {
        let params = GradingParams::default();
        let modules = DEFAULT_PIPELINE_ORDER
            .iter()
            .map(|&id| PipelineModule {
                id: id.to_string(),
                enabled: true,
                module: if id == "renderer" {
                    Module::Renderer {
                        tone_mapping,
                        exposure,
                    }
                } else {
                    new_module(id, &params)
                },
            })
            .collect();
        Self {
            lut_size: 32,
            modules,
            lut_texture: None,
            lut_needs_update: true,
            original_pipeline_settings: None,
        }
    }

    /// `modulesMap.get( id )`.
    pub fn module(&self, id: &str) -> Option<&PipelineModule> {
        self.modules.iter().find(|entry| entry.id == id)
    }

    /// `modulesMap.get( id )`, to change it.
    pub fn module_mut(&mut self, id: &str) -> Option<&mut PipelineModule> {
        self.modules.iter_mut().find(|entry| entry.id == id)
    }

    /// `modulesMap.get( 'renderer' ).params`: the tone mapping the table was
    /// made for, and its exposure.
    pub fn renderer_settings(&self) -> (ToneMapping, f64) {
        match self.module("renderer").map(|entry| &entry.module) {
            Some(Module::Renderer {
                tone_mapping,
                exposure,
            }) => (*tone_mapping, *exposure),
            _ => (ToneMapping::None, 1.0),
        }
    }

    /// `_onParamChange()`: the live table is made again on the next
    /// [`update`](Self::update).
    pub fn set_needs_update(&mut self) {
        self.lut_needs_update = true;
    }

    /// `load( { params } )`: a pipeline of the modules `params` puts to use, in
    /// the fixed order; the default one if it is neutral. A module already in
    /// the pipeline keeps its `enabled`.
    ///
    /// As upstream, a colour wheel that was not in the pipeline is added at
    /// zero, whatever `params` has for it: `_addCardAt()` gives the wheel the
    /// whole `params` object, which has no `r`, `g` or `b` of its own. From
    /// `Neutral (Default)` every wheel is there; from `High Contrast B&W`,
    /// which uses none, the shadows and highlights of the next preset are lost.
    pub fn load(&mut self, params: &GradingParams) {
        let wheel = |w: &Wheel| w.r != 0.0 || w.g != 0.0 || w.b != 0.0;
        let bent = |points: &[CurvePoint]| points.iter().any(|p| p.x != p.y);
        let curves = &params.curves;
        // The green curve is not looked at, upstream.
        let curves_active =
            curves.rgb.len() > 2 || bent(&curves.rgb) || bent(&curves.red) || bent(&curves.blue);

        let steps = [
            (
                "whiteBalance",
                params.temperature != 0.0 || params.tint != 0.0,
            ),
            ("exposure", params.exposure != 0.0),
            ("brightness", params.brightness != 0.0),
            ("hue", params.hue_shift != 0.0),
            ("lift", wheel(&params.lift)),
            ("gammaBal", wheel(&params.gamma_bal)),
            ("gain", wheel(&params.gain)),
            ("offset", wheel(&params.offset)),
            ("curves", curves_active),
            ("contrast", params.contrast != 1.0),
            ("saturation", params.saturation != 1.0),
            ("vibrance", params.vibrance != 0.0),
        ];

        let target_order: Vec<&str> = if steps.iter().all(|(_, active)| !active) {
            DEFAULT_PIPELINE_ORDER.to_vec()
        } else {
            std::iter::once("renderer")
                .chain(steps.iter().filter(|(_, on)| *on).map(|(id, _)| *id))
                .chain(std::iter::once("output"))
                .collect()
        };

        let mut previous = std::mem::take(&mut self.modules);
        for id in target_order {
            let entry = match previous.iter().position(|entry| entry.id == id) {
                Some(index) => {
                    let mut entry = previous.swap_remove(index);
                    apply_params_to_module(&mut entry.module, params);
                    entry
                }
                None => PipelineModule {
                    id: id.to_string(),
                    enabled: true,
                    module: new_module(id, params),
                },
            };
            self.modules.push(entry);
        }

        self.set_needs_update();
    }

    /// `generate3DLUTData( size )`: `size³` RGBA texels, red fastest, alpha 1.
    pub fn generate_3d_lut_data(&self, size: u32) -> Vec<f32> {
        let norm = 1.0 / (f64::from(size) - 1.0);
        let active: Vec<&Module> = self
            .modules
            .iter()
            .filter(|entry| entry.enabled)
            .map(|entry| &entry.module)
            .collect();

        let mut buffer = Vec::with_capacity((size * size * size * 4) as usize);
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    let pixel = active
                        .iter()
                        .fold([r, g, b].map(|i| f64::from(i) * norm), |pixel, module| {
                            module.apply_pixel(pixel)
                        });
                    // Share the same output range with the 8-bit PNG export.
                    buffer.extend(pixel.map(|c| clamp01(c) as f32));
                    buffer.push(1.0);
                }
            }
        }
        buffer
    }

    /// `sceneGradingEnabled`.
    pub fn scene_grading_enabled(&self) -> bool {
        self.original_pipeline_settings.is_some()
    }

    /// `_toggleSceneGrading( enable )`, the Live Preview button: puts the table
    /// after `pipeline`'s output, or takes it off and restores what was there.
    ///
    /// While it is on, call [`update`](Self::update) before each frame.
    pub fn toggle_scene_grading(
        &mut self,
        enable: bool,
        renderer: &mut Renderer,
        pipeline: &mut RenderPipeline,
    ) {
        if enable {
            self.lut_needs_update = true;
            self.apply_live_grading(renderer, pipeline);
        } else {
            self.remove_live_grading(renderer, pipeline);
        }
    }

    /// `update()`: applies what has changed since the last frame to the live
    /// table. It does nothing when nothing has, or when grading is off.
    pub fn update(&mut self, renderer: &mut Renderer, pipeline: &mut RenderPipeline) {
        if self.scene_grading_enabled() && self.lut_needs_update {
            self.apply_live_grading(renderer, pipeline);
        }
    }

    /// `_applyLiveGrading()`.
    fn apply_live_grading(&mut self, renderer: &mut Renderer, pipeline: &mut RenderPipeline) {
        let size = self.lut_size;
        let bytes: Vec<u8> = self
            .generate_3d_lut_data(size)
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        match &self.lut_texture {
            Some(texture) if texture.size().0 == size => texture.set_data(bytes),
            _ => {
                let texture =
                    Data3DTexture::new(bytes, size, size, size, wgpu::TextureFormat::Rgba32Float);
                texture.set_min_filter(MinFilter::Linear);
                texture.set_mag_filter(TextureFilter::Linear);
                self.lut_texture = Some(texture);
            }
        }
        self.lut_needs_update = false;

        let (tone_mapping, exposure) = self.renderer_settings();
        let original =
            self.original_pipeline_settings
                .get_or_insert_with(|| OriginalPipelineSettings {
                    output_node: pipeline.output_node.clone(),
                    output_color_transform: pipeline.output_color_transform,
                    renderer_tone_mapping: renderer.tone_mapping,
                    renderer_exposure: renderer.tone_mapping_exposure,
                });

        renderer.tone_mapping = tone_mapping;
        renderer.tone_mapping_exposure = exposure;
        pipeline.output_color_transform = false;

        if let (Some(input), Some(texture)) = (&original.output_node, &self.lut_texture) {
            let output_pass = if original.output_color_transform {
                render_output(input.clone(), tone_mapping)
            } else {
                input.clone()
            };
            pipeline.output_node = Some(
                lut_3d(
                    output_pass,
                    &texture_3d_sampled(texture),
                    f64::from(size),
                    float(1.0),
                )
                .node(),
            );
        }
    }

    /// `_removeLiveGrading()`.
    fn remove_live_grading(&mut self, renderer: &mut Renderer, pipeline: &mut RenderPipeline) {
        if let Some(original) = self.original_pipeline_settings.take() {
            pipeline.output_node = original.output_node;
            pipeline.output_color_transform = original.output_color_transform;
            renderer.tone_mapping = original.renderer_tone_mapping;
            renderer.tone_mapping_exposure = original.renderer_exposure;
        }
        self.lut_texture = None;
    }
}

/// `DEFAULT_PIPELINE_ORDER`.
const DEFAULT_PIPELINE_ORDER: [&str; 10] = [
    "renderer",
    "whiteBalance",
    "lift",
    "gammaBal",
    "gain",
    "offset",
    "curves",
    "saturation",
    "vibrance",
    "output",
];

/// `_addCardAt( id, …, params, id )`'s `new`.
fn new_module(id: &str, params: &GradingParams) -> Module {
    // See `ColorGrading::load()` for why a wheel starts at zero.
    let wheel = |mode| Module::ColorWheel {
        mode,
        r: 0.0,
        g: 0.0,
        b: 0.0,
        y: 0.0,
    };
    match id {
        "whiteBalance" => Module::WhiteBalance {
            temperature: params.temperature,
            tint: params.tint,
        },
        "exposure" => Module::Exposure {
            exposure: params.exposure,
        },
        "brightness" => Module::Brightness {
            brightness: params.brightness,
        },
        "hue" => Module::Hue {
            hue_shift: params.hue_shift,
        },
        "lift" => wheel(WheelMode::Lift),
        "gammaBal" => wheel(WheelMode::GammaBal),
        "gain" => wheel(WheelMode::Gain),
        "offset" => wheel(WheelMode::Offset),
        "curves" => Module::Curves(params.curves.clone()),
        "contrast" => Module::Contrast {
            contrast: params.contrast,
            contrast_pivot: params.contrast_pivot,
        },
        "saturation" => Module::Saturation {
            saturation: params.saturation,
        },
        "vibrance" => Module::Vibrance {
            vibrance: params.vibrance,
        },
        "renderer" => Module::Renderer {
            tone_mapping: ToneMapping::None,
            exposure: 1.0,
        },
        _ => Module::Output,
    }
}

/// `_applyParamsToModule()`: a module that stays takes its values from
/// `params`.
fn apply_params_to_module(module: &mut Module, params: &GradingParams) {
    match module {
        // `params` has no `rendererToneMapping`, so the renderer keeps its own.
        Module::Renderer { .. } | Module::Output | Module::ImportedCube { .. } => {}
        Module::ColorWheel { mode, r, g, b, y } => {
            let wheel = match mode {
                WheelMode::Lift => params.lift,
                WheelMode::GammaBal => params.gamma_bal,
                WheelMode::Gain => params.gain,
                WheelMode::Offset => params.offset,
            };
            (*r, *g, *b) = (wheel.r, wheel.g, wheel.b);
            if let Some(value) = wheel.y {
                *y = value;
            }
        }
        Module::WhiteBalance { temperature, tint } => {
            (*temperature, *tint) = (params.temperature, params.tint);
        }
        Module::Exposure { exposure } => *exposure = params.exposure,
        Module::Brightness { brightness } => *brightness = params.brightness,
        Module::Hue { hue_shift } => *hue_shift = params.hue_shift,
        Module::Curves(curves) => *curves = params.curves.clone(),
        Module::Contrast {
            contrast,
            contrast_pivot,
        } => (*contrast, *contrast_pivot) = (params.contrast, params.contrast_pivot),
        Module::Saturation { saturation } => *saturation = params.saturation,
        Module::Vibrance { vibrance } => *vibrance = params.vibrance,
    }
}
