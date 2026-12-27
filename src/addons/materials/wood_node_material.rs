//! `WoodNodeMaterial.js` — ten woods in four finishes, their grain computed
//! from the local position.
//!
//! The figure is Blender's: the position is warped by three layers of
//! `mx_noise_vec3`, the distance from the trunk's axis in the warped space
//! gives the rings, and a splotch noise and a voronoi cell pattern are mixed
//! over them in soft light.
//!
//! One graph serves every material, as in three: the module's `colorNode` is
//! built once, and its nineteen uniforms read the drawn material's
//! [`WoodParameters`] before each draw. A page of forty woods compiles the two
//! programs a raw and a coated finish need, and editing
//! [`WoodNodeMaterial::parameters`] reaches the next frame.

use std::cell::RefCell;
use std::rc::Rc;

use crate::materials::{MeshPhysicalNodeMaterial, SubclassProperties};
use crate::math::{Color, Matrix4};
use crate::nodes::code::CodeDef;
use crate::nodes::materialx::{mx_noise_float, mx_noise_vec3};
use crate::nodes::node::Lazy;
use crate::nodes::tsl::{
    boolean, call_wgsl, float, length, material_clearcoat, max, min_of, mix, position_local,
    position_view, smoothstep, to_const, uniform_frame, vec3, vec3_join, vec4_join, wgsl_fn,
};
use crate::nodes::{NodeFrame, NodeRef, Type};

/// `WoodGenuses`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WoodGenus {
    /// `'teak'`, the default.
    #[default]
    Teak,
    /// `'walnut'`.
    Walnut,
    /// `'white_oak'`.
    WhiteOak,
    /// `'pine'`.
    Pine,
    /// `'poplar'`.
    Poplar,
    /// `'maple'`.
    Maple,
    /// `'red_oak'`.
    RedOak,
    /// `'cherry'`.
    Cherry,
    /// `'cedar'`.
    Cedar,
    /// `'mahogany'`.
    Mahogany,
}

impl WoodGenus {
    /// `WoodGenuses`, in three's order.
    pub const ALL: [WoodGenus; 10] = [
        WoodGenus::Teak,
        WoodGenus::Walnut,
        WoodGenus::WhiteOak,
        WoodGenus::Pine,
        WoodGenus::Poplar,
        WoodGenus::Maple,
        WoodGenus::RedOak,
        WoodGenus::Cherry,
        WoodGenus::Cedar,
        WoodGenus::Mahogany,
    ];

    /// The string three.js names the genus by.
    pub fn name(self) -> &'static str {
        match self {
            WoodGenus::Teak => "teak",
            WoodGenus::Walnut => "walnut",
            WoodGenus::WhiteOak => "white_oak",
            WoodGenus::Pine => "pine",
            WoodGenus::Poplar => "poplar",
            WoodGenus::Maple => "maple",
            WoodGenus::RedOak => "red_oak",
            WoodGenus::Cherry => "cherry",
            WoodGenus::Cedar => "cedar",
            WoodGenus::Mahogany => "mahogany",
        }
    }
}

/// `Finishes`: the clear coat over the wood.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Finish {
    /// `'raw'`, the default: no coat.
    #[default]
    Raw,
    /// `'matte'`: a coat of roughness 1.
    Matte,
    /// `'semigloss'`: a coat of roughness 0.4.
    Semigloss,
    /// `'gloss'`: a coat of roughness 0.1.
    Gloss,
}

impl Finish {
    /// `Finishes`, in three's order.
    pub const ALL: [Finish; 4] = [Finish::Raw, Finish::Matte, Finish::Semigloss, Finish::Gloss];

    /// The string three.js names the finish by.
    pub fn name(self) -> &'static str {
        match self {
            Finish::Raw => "raw",
            Finish::Matte => "matte",
            Finish::Semigloss => "semigloss",
            Finish::Gloss => "gloss",
        }
    }
}

/// The parameters object `WoodNodeMaterial`'s constructor takes, and the
/// properties it leaves on the material.
///
/// [`Default`] is what three merges a partial object over: teak, raw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WoodParameters {
    /// The transform from the mesh's local space into the trunk's, whose axis
    /// is z.
    pub transformation_matrix: Matrix4,
    /// How strongly the largest warp grows away from the axis.
    pub center_size: f64,
    /// The largest warp's scale across the grain.
    pub large_warp_scale: f64,
    /// The largest warp's scale along the grain.
    pub large_grain_stretch: f64,
    /// The second warp's strength.
    pub small_warp_strength: f64,
    /// The second warp's scale across the grain.
    pub small_warp_scale: f64,
    /// The third warp's strength.
    pub fine_warp_strength: f64,
    /// The third warp's scale across the grain.
    pub fine_warp_scale: f64,
    /// The width of one ring.
    pub ring_thickness: f64,
    /// Where in a ring its dark edge ends.
    pub ring_bias: f64,
    /// How much the rings' widths vary.
    pub ring_size_variance: f64,
    /// The scale of that variation.
    pub ring_variance_scale: f64,
    /// How far across a ring the pattern runs.
    pub bark_thickness: f64,
    /// The splotches' scale.
    pub splotch_scale: f64,
    /// The splotches' weight in the soft-light mix.
    pub splotch_intensity: f64,
    /// The cells' scale.
    pub cell_scale: f64,
    /// The cells' size.
    pub cell_size: f64,
    /// The grain's dark colour.
    pub dark_grain_color: Color,
    /// The grain's light colour.
    pub light_grain_color: Color,
    /// The clear coat's strength. Read once, by
    /// [`WoodNodeMaterial::new`]: three makes a constant of it.
    pub clearcoat: f64,
    /// The clear coat's roughness. Read once, by [`WoodNodeMaterial::new`],
    /// into the material's own `clearcoat_roughness`.
    pub clearcoat_roughness: f64,
    /// `clearcoatDarken`, which three carries and never reads back from a
    /// material: its shared colour node multiplies by the raw finish's 1.
    pub clearcoat_darken: f64,
}

impl Default for WoodParameters {
    fn default() -> Self {
        get_wood_preset(WoodGenus::default(), Finish::default())
    }
}

/// `GetWoodPreset( genus, finish )`.
pub fn get_wood_preset(genus: WoodGenus, finish: Finish) -> WoodParameters {
    let (clearcoat_darken, clearcoat_roughness, clearcoat) = match finish {
        Finish::Gloss => (0.2, 0.1, 1.0),
        Finish::Semigloss => (0.4, 0.4, 1.0),
        Finish::Matte => (0.6, 1.0, 1.0),
        Finish::Raw => (1.0, 0.0, 0.0),
    };

    match genus {
        WoodGenus::Teak => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.11,
            large_warp_scale: 0.32,
            large_grain_stretch: 0.24,
            small_warp_strength: 0.059,
            small_warp_scale: 2.0,
            fine_warp_strength: 0.006,
            fine_warp_scale: 32.8,
            ring_thickness: 1.0 / 34.0,
            ring_bias: 0.03,
            ring_size_variance: 0.03,
            ring_variance_scale: 4.4,
            bark_thickness: 0.3,
            splotch_scale: 0.2,
            splotch_intensity: 0.541,
            cell_scale: 910.0,
            cell_size: 0.1,
            dark_grain_color: Color::from_hex(0x0c0504),
            light_grain_color: Color::from_hex(0x926c50),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
        WoodGenus::Walnut => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.07,
            large_warp_scale: 0.42,
            large_grain_stretch: 0.34,
            small_warp_strength: 0.016,
            small_warp_scale: 10.3,
            fine_warp_strength: 0.028,
            fine_warp_scale: 12.7,
            ring_thickness: 1.0 / 32.0,
            ring_bias: 0.08,
            ring_size_variance: 0.03,
            ring_variance_scale: 5.5,
            bark_thickness: 0.98,
            splotch_scale: 1.84,
            splotch_intensity: 0.97,
            cell_scale: 710.0,
            cell_size: 0.31,
            dark_grain_color: Color::from_hex(0x311e13),
            light_grain_color: Color::from_hex(0x523424),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
        WoodGenus::WhiteOak => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.23,
            large_warp_scale: 0.21,
            large_grain_stretch: 0.21,
            small_warp_strength: 0.034,
            small_warp_scale: 2.44,
            fine_warp_strength: 0.01,
            fine_warp_scale: 14.3,
            ring_thickness: 1.0 / 34.0,
            ring_bias: 0.82,
            ring_size_variance: 0.16,
            ring_variance_scale: 1.4,
            bark_thickness: 0.7,
            splotch_scale: 0.2,
            splotch_intensity: 0.541,
            cell_scale: 800.0,
            cell_size: 0.28,
            dark_grain_color: Color::from_hex(0x8b4c21),
            light_grain_color: Color::from_hex(0xc57e43),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
        WoodGenus::Pine => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.23,
            large_warp_scale: 0.21,
            large_grain_stretch: 0.18,
            small_warp_strength: 0.041,
            small_warp_scale: 2.44,
            fine_warp_strength: 0.006,
            fine_warp_scale: 23.2,
            ring_thickness: 1.0 / 24.0,
            ring_bias: 0.1,
            ring_size_variance: 0.07,
            ring_variance_scale: 5.0,
            bark_thickness: 0.35,
            splotch_scale: 0.51,
            splotch_intensity: 3.32,
            cell_scale: 1480.0,
            cell_size: 0.07,
            dark_grain_color: Color::from_hex(0xc58355),
            light_grain_color: Color::from_hex(0xd19d61),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
        WoodGenus::Poplar => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.43,
            large_warp_scale: 0.33,
            large_grain_stretch: 0.18,
            small_warp_strength: 0.04,
            small_warp_scale: 4.3,
            fine_warp_strength: 0.004,
            fine_warp_scale: 33.6,
            ring_thickness: 1.0 / 37.0,
            ring_bias: 0.07,
            ring_size_variance: 0.03,
            ring_variance_scale: 3.8,
            bark_thickness: 0.3,
            splotch_scale: 1.92,
            splotch_intensity: 0.71,
            cell_scale: 830.0,
            cell_size: 0.04,
            dark_grain_color: Color::from_hex(0x716347),
            light_grain_color: Color::from_hex(0x998966),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
        WoodGenus::Maple => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.4,
            large_warp_scale: 0.38,
            large_grain_stretch: 0.25,
            small_warp_strength: 0.067,
            small_warp_scale: 2.5,
            fine_warp_strength: 0.005,
            fine_warp_scale: 33.6,
            ring_thickness: 1.0 / 35.0,
            ring_bias: 0.1,
            ring_size_variance: 0.07,
            ring_variance_scale: 4.6,
            bark_thickness: 0.61,
            splotch_scale: 0.46,
            splotch_intensity: 1.49,
            cell_scale: 800.0,
            cell_size: 0.03,
            dark_grain_color: Color::from_hex(0xb08969),
            light_grain_color: Color::from_hex(0xbc9d7d),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
        WoodGenus::RedOak => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.21,
            large_warp_scale: 0.24,
            large_grain_stretch: 0.25,
            small_warp_strength: 0.044,
            small_warp_scale: 2.54,
            fine_warp_strength: 0.01,
            fine_warp_scale: 14.5,
            ring_thickness: 1.0 / 34.0,
            ring_bias: 0.92,
            ring_size_variance: 0.03,
            ring_variance_scale: 5.6,
            bark_thickness: 1.01,
            splotch_scale: 0.28,
            splotch_intensity: 3.48,
            cell_scale: 800.0,
            cell_size: 0.25,
            dark_grain_color: Color::from_hex(0xaf613b),
            light_grain_color: Color::from_hex(0xe0a27a),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
        WoodGenus::Cherry => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.33,
            large_warp_scale: 0.11,
            large_grain_stretch: 0.33,
            small_warp_strength: 0.024,
            small_warp_scale: 2.48,
            fine_warp_strength: 0.01,
            fine_warp_scale: 15.3,
            ring_thickness: 1.0 / 36.0,
            ring_bias: 0.02,
            ring_size_variance: 0.04,
            ring_variance_scale: 6.5,
            bark_thickness: 0.09,
            splotch_scale: 1.27,
            splotch_intensity: 1.24,
            cell_scale: 1530.0,
            cell_size: 0.15,
            dark_grain_color: Color::from_hex(0x913f27),
            light_grain_color: Color::from_hex(0xb45837),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
        WoodGenus::Cedar => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.11,
            large_warp_scale: 0.39,
            large_grain_stretch: 0.12,
            small_warp_strength: 0.061,
            small_warp_scale: 1.9,
            fine_warp_strength: 0.006,
            fine_warp_scale: 4.8,
            ring_thickness: 1.0 / 25.0,
            ring_bias: 0.01,
            ring_size_variance: 0.07,
            ring_variance_scale: 6.7,
            bark_thickness: 0.1,
            splotch_scale: 0.61,
            splotch_intensity: 2.54,
            cell_scale: 630.0,
            cell_size: 0.19,
            dark_grain_color: Color::from_hex(0x9a5b49),
            light_grain_color: Color::from_hex(0xae745e),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
        WoodGenus::Mahogany => WoodParameters {
            transformation_matrix: Matrix4::identity(),
            center_size: 1.25,
            large_warp_scale: 0.26,
            large_grain_stretch: 0.29,
            small_warp_strength: 0.044,
            small_warp_scale: 2.54,
            fine_warp_strength: 0.01,
            fine_warp_scale: 15.3,
            ring_thickness: 1.0 / 38.0,
            ring_bias: 0.01,
            ring_size_variance: 0.33,
            ring_variance_scale: 1.2,
            bark_thickness: 0.07,
            splotch_scale: 0.77,
            splotch_intensity: 1.39,
            cell_scale: 1400.0,
            cell_size: 0.23,
            dark_grain_color: Color::from_hex(0x501d12),
            light_grain_color: Color::from_hex(0x6d3722),
            clearcoat,
            clearcoat_roughness,
            clearcoat_darken,
        },
    }
}

/// `mapRange( x, fromMin, fromMax, toMin, toMax, clmp )`. The clamp takes
/// `toMin` for the lower bound even where the range runs downwards, so a
/// descending one is `toMin` throughout.
fn map_range(
    x: &NodeRef,
    from_min: &NodeRef,
    from_max: &NodeRef,
    to_min: &NodeRef,
    to_max: &NodeRef,
) -> NodeRef {
    let factor = x.sub(from_min).div(from_max.sub(from_min));
    let result = to_const(None, to_min.add(factor.mul(to_max.sub(to_min))));

    boolean(true).select(max(min_of(&result, to_max), to_min), result)
}

/// `voronoi3d( x, smoothness, randomness )`, which the JS writes in WGSL.
fn voronoi3d(x: NodeRef, smoothness: f64, randomness: f64) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<CodeDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| c.get(|| wgsl_fn(include_str!("voronoi3d.wgsl"), vec![])));
    call_wgsl(
        &def,
        vec![
            ("x", x),
            ("smoothness", float(smoothness)),
            ("randomness", float(randomness)),
        ],
    )
}

/// `softLightMix( t, col1, col2 )`.
fn soft_light_mix(t: &NodeRef, col1: &NodeRef, col2: &NodeRef) -> NodeRef {
    let tm = float(1.0).sub(t);

    let one = vec3(1.0, 1.0, 1.0);
    let scr = one.sub(one.sub(col2).mul(one.sub(col1)));

    tm.mul(col1)
        .add(t.mul(one.sub(col1).mul(col2).mul(col1).add(col1.mul(scr))))
}

/// `noise1Norm( p )`.
fn noise1_norm(p: NodeRef) -> NodeRef {
    mx_noise_float(p, 1.0, 0.0).mul(0.5).add(0.5)
}

/// `noise3Norm( p )`.
fn noise3_norm(p: NodeRef) -> NodeRef {
    mx_noise_vec3(p, 1.0, 0.0).mul(0.5).add(0.5)
}

/// `woodCenter( p, centerSize )`.
fn wood_center(p: &NodeRef, center_size: &NodeRef) -> NodeRef {
    let pxy_center = length(p.mul(vec3(1.0, 1.0, 0.0)));

    map_range(
        &pxy_center,
        &float(0.0),
        &float(1.0),
        &float(0.0),
        center_size,
    )
}

/// `spaceWarp( p, warpStrength, xyScale, zScale )`.
fn space_warp(
    p: &NodeRef,
    warp_strength: &NodeRef,
    xy_scale: impl Into<NodeRef>,
    z_scale: impl Into<NodeRef>,
) -> NodeRef {
    let xy_scale = xy_scale.into();
    let combined_xyz = vec3_join(vec![xy_scale.clone(), xy_scale, z_scale.into()]).mul(p);
    let noise = noise3_norm(combined_xyz.mul(1.6 * 1.5))
        .sub(0.5)
        .mul(warp_strength);
    let p_xy = to_const(None, p.mul(vec3(1.0, 1.0, 0.0)));
    let normalized_xy = p_xy.normalize();

    noise.mul(normalized_xy).add(p_xy)
}

/// `woodRings( w, ringThickness, ringBias, ringSizeVariance,
/// ringVarianceScale, barkThickness )`.
fn wood_rings(
    w: &NodeRef,
    ring_thickness: &NodeRef,
    ring_bias: &NodeRef,
    ring_size_variance: &NodeRef,
    ring_variance_scale: &NodeRef,
    bark_thickness: &NodeRef,
) -> NodeRef {
    let rings = to_const(
        None,
        noise1_norm(w.mul(ring_variance_scale))
            .mul(ring_size_variance)
            .add(w)
            .mul(ring_thickness)
            .fract()
            .mul(bark_thickness),
    );

    let (zero, one) = (float(0.0), float(1.0));
    let sharp_rings = min_of(
        map_range(&rings, &zero, ring_bias, &zero, &one),
        map_range(&rings, ring_bias, &one, &one, &zero),
    );

    let blur_amount = to_const(None, max(length(position_view()).div(10.0), float(1.0)));

    smoothstep(blur_amount.negate(), blur_amount, sharp_rings.sub(0.5))
        .mul(0.5)
        .add(0.5)
}

/// `woodDetail( warp, p, y, splotchScale )`.
fn wood_detail(warp: &NodeRef, p: &NodeRef, y: NodeRef, splotch_scale: &NodeRef) -> NodeRef {
    let pi2 = float(std::f64::consts::TAU);
    let radial_coords = to_const(
        None,
        warp.y()
            .atan2(warp.x())
            .div(&pi2)
            .add(0.5)
            .clamp(0.0, 1.0)
            .mul(pi2.mul(3.0)),
    );
    let combined_xyz = vec3_join(vec![radial_coords.sin(), y, radial_coords.cos().mul(p.z())]);
    let scaled = vec3(0.1, 1.19, 0.05).mul(combined_xyz);

    noise1_norm(scaled.mul(splotch_scale))
}

/// `cellStructure( p, cellScale, cellSize )`.
fn cell_structure(p: &NodeRef, cell_scale: &NodeRef, cell_size: NodeRef) -> NodeRef {
    let warp = space_warp(
        &to_const(None, p.mul(cell_scale.div(50.0))),
        &cell_scale.div(1000.0),
        0.1,
        1.77,
    );
    let cells = voronoi3d(vec3_join(vec![warp.xy().mul(75.0), float(0.0)]), 0.5, 1.0);
    let cell_size = to_const(None, cell_size);

    map_range(
        &cells,
        &cell_size,
        &cell_size.add(0.21),
        &float(0.0),
        &float(1.0),
    )
}

/// `uniform( … ).onObjectUpdate( ( { material } ) => material[ name ] )`: one
/// of [`WoodParameters`] off the material being drawn. The initial value,
/// three's teak and raw, is what a draw with any other material gets.
fn parameter(ty: Type, read: impl Fn(&WoodParameters) -> Vec<f64> + 'static) -> NodeRef {
    let initial = WoodParameters::default();
    uniform_frame(ty, move |frame: &NodeFrame| {
        let parameters = frame
            .material
            .and_then(|material| material.subclass.as_ref())
            .and_then(|subclass| subclass.get::<RefCell<WoodParameters>>());
        match parameters {
            Some(parameters) => read(&parameters.borrow()),
            None => read(&initial),
        }
    })
}

/// The module's `colorNode`: `wood( … ).mul( params.clearcoatDarken )`.
fn color_node() -> NodeRef {
    thread_local! { static CELL: Lazy<NodeRef> = const { Lazy::new() }; }
    CELL.with(|c| c.get(build_color_node))
}

fn build_color_node() -> NodeRef {
    let number = |read: fn(&WoodParameters) -> f64| parameter(Type::F32, move |p| vec![read(p)]);
    let color = |read: fn(&WoodParameters) -> Color| {
        parameter(Type::Vec3, move |p| read(p).to_array().to_vec())
    };

    let center_size = number(|p| p.center_size);
    let large_warp_scale = number(|p| p.large_warp_scale);
    let large_grain_stretch = number(|p| p.large_grain_stretch);
    let small_warp_strength = number(|p| p.small_warp_strength);
    let small_warp_scale = number(|p| p.small_warp_scale);
    let fine_warp_strength = number(|p| p.fine_warp_strength);
    let fine_warp_scale = number(|p| p.fine_warp_scale);
    let ring_thickness = number(|p| p.ring_thickness);
    let ring_bias = number(|p| p.ring_bias);
    let ring_size_variance = number(|p| p.ring_size_variance);
    let ring_variance_scale = number(|p| p.ring_variance_scale);
    let bark_thickness = number(|p| p.bark_thickness);
    let splotch_scale = number(|p| p.splotch_scale);
    let splotch_intensity = number(|p| p.splotch_intensity);
    let cell_scale = number(|p| p.cell_scale);
    let cell_size = number(|p| p.cell_size);
    let dark_grain_color = color(|p| p.dark_grain_color);
    let light_grain_color = color(|p| p.light_grain_color);
    let transformation_matrix =
        parameter(Type::Mat4, |p| p.transformation_matrix.elements.to_vec());

    // `wood( … )`.
    let p = transformation_matrix
        .mul(vec4_join(vec![position_local(), float(1.0)]))
        .xyz();
    let center = wood_center(&p, &center_size);
    let main_warp = to_const(
        None,
        space_warp(
            &to_const(
                None,
                space_warp(&p, &center, large_warp_scale, large_grain_stretch),
            ),
            &small_warp_strength,
            small_warp_scale,
            0.17,
        ),
    );
    let detail_warp = to_const(
        None,
        space_warp(&main_warp, &fine_warp_strength, fine_warp_scale, 0.17),
    );
    let rings = wood_rings(
        &to_const(None, length(&detail_warp)),
        &float(1.0).div(ring_thickness),
        &ring_bias,
        &ring_size_variance,
        &ring_variance_scale,
        &bark_thickness,
    );
    let detail = to_const(
        None,
        wood_detail(&detail_warp, &p, length(&detail_warp), &splotch_scale),
    );
    let cells = cell_structure(
        &main_warp,
        &cell_scale,
        cell_size.div(max(length(position_view()).mul(10.0), float(1.0))),
    );
    let base_color = to_const(None, mix(dark_grain_color, light_grain_color, rings));

    let grain = soft_light_mix(
        &splotch_intensity,
        &to_const(None, soft_light_mix(&float(0.407), &base_color, &cells)),
        &detail,
    );

    grain.mul(WoodParameters::default().clearcoat_darken)
}

/// `WoodNodeMaterial`: a [`MeshPhysicalNodeMaterial`] with the shared grain
/// for its `color_node`.
///
/// ```
/// use three_rs::addons::materials::{Finish, WoodGenus, WoodNodeMaterial, WoodParameters};
///
/// // A preset, for a common wood.
/// let walnut = WoodNodeMaterial::from_preset(WoodGenus::Walnut, Finish::Gloss);
///
/// // Teak with thinner rings, under a coat.
/// let custom = WoodNodeMaterial::new(WoodParameters {
///     ring_thickness: 1.0 / 50.0,
///     clearcoat: 1.0,
///     ..WoodParameters::default()
/// });
/// // The mesh takes `custom.material`; this edits the grain from then on.
/// custom.parameters.borrow_mut().cell_scale = 700.0;
/// # let _ = walnut;
/// ```
#[derive(Clone, Debug)]
pub struct WoodNodeMaterial {
    /// The material, for a mesh.
    pub material: MeshPhysicalNodeMaterial,
    /// The properties the grain's uniforms read before every draw. Shared
    /// with [`material`](Self::material), and with its clones.
    pub parameters: Rc<RefCell<WoodParameters>>,
}

impl WoodNodeMaterial {
    /// `new WoodNodeMaterial( params )`.
    pub fn new(params: WoodParameters) -> Self {
        let parameters = Rc::new(RefCell::new(params));

        // `extends THREE.MeshPhysicalMaterial`.
        let mut material = MeshPhysicalNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 1.0, 0.0);
        material.subclass = Some(SubclassProperties::new(parameters.clone()));
        material.clearcoat = params.clearcoat;
        material.color_node = Some(color_node());
        // `clearcoatNode` is the number itself, which `setupVariants()` tests
        // for truth: 0 is not null, so the coat's lobe is compiled in, and is
        // false, so its strength is the `materialClearcoat` uniform.
        material.clearcoat_node = Some(if params.clearcoat == 0.0 {
            material_clearcoat()
        } else {
            float(params.clearcoat)
        });
        material.clearcoat_roughness = params.clearcoat_roughness;

        Self {
            material,
            parameters,
        }
    }

    /// `WoodNodeMaterial.fromPreset( genus, finish )`.
    pub fn from_preset(genus: WoodGenus, finish: Finish) -> Self {
        Self::new(get_wood_preset(genus, finish))
    }
}
