//! Port of `three.js/examples/jsm/objects/SkyMesh.js` — the Preetham
//! analytic daylight model as a node, [`SkyNode`], and as a unit box seen from
//! inside that shows it, [`SkyMesh`]: wavelength-dependent aerosols,
//! stratospheric absorption, a limb-darkened sun disc and a cloud slab that
//! reads its gradient noise from a texture baked once on the GPU.
//!
//! Upstream's `SkyMesh extends Mesh`; the port's [`Mesh`] is a constructor
//! returning a scene-graph [`ObjectRef`], so [`SkyMesh`] holds that node next to
//! the uniforms, which upstream keeps as fields of the mesh itself. Each
//! uniform is a [`SettableValue`]: `sky.rayleigh.value = 3` is
//! `sky.rayleigh.set( vec![ 3.0 ] )`, and a colour or a position is set as
//! three components.
//!
//! The shader is `SkyNode.setup()` node for node. The per-frame half (the sun
//! direction, its intensity and the extinction coefficients) is written as
//! ordinary expressions behind `varying()`, so it runs in the vertex stage of
//! whatever samples the node.

use crate::core::ObjectRef;
use crate::geometries::box_geometry;
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::nodes::display::{owned_by, RttNode, RttOptions};
use crate::nodes::node::{FnDef, Lazy, SettableValue, UniformSource};
use crate::nodes::tsl::{
    block, by_depth_direction, call, camera_position, dot, exp, float, floor, fract, if_then,
    inverse_sqrt, log2, loop_n, max, min_of, mix, mod_, model_view_projection, position_world,
    shader_fn, smoothstep, time, to_const, to_temp, to_var, to_varying, uniform_render,
    uniform_settable, uv, vec2, vec2_join, vec3, vec3s, vec4_join,
};
use crate::nodes::{NodeRef, Type};
use crate::objects::Mesh;
use crate::textures::{MinFilter, TextureFilter, Wrapping};

use std::rc::Rc;

/// The cloud noise is baked into a texture of `NOISE_SIZE` texels that tiles
/// over [`NOISE_CELLS`] noise cells.
const NOISE_SIZE: u32 = 512;
const NOISE_CELLS: u32 = 32;
/// `log2( 2.08 )`, the mipmap step between noise octaves.
const OCTAVE_LEVEL: f64 = 1.0566;

/// `const gradient = Fn( ( [ i ] ) => { … }, { i: 'vec2', return: 'vec2' } )`:
/// the gradient at a lattice corner, wrapped so the texture tiles; a sinless
/// hash, so every GPU produces the same clouds.
fn gradient(i: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(None, vec![("i", Type::Vec2)], Type::Vec2, |args| {
                let p = to_var(
                    None,
                    fract(
                        mod_(args[0].clone(), f64::from(NOISE_CELLS))
                            .swizzle("xyx")
                            .mul(vec3(0.1031, 0.1030, 0.0973)),
                    ),
                );
                let add = p.add_assign(dot(p.clone(), p.swizzle("yzx").add(33.33)));

                block(
                    vec![p.clone(), add],
                    fract(p.swizzle("xx").add(p.swizzle("yz")).mul(p.swizzle("zy")))
                        .mul(2.0)
                        .sub(1.0),
                )
            })
        })
    });
    call(&def, vec![i])
}

/// `const noise = Fn( ( [ p ] ) => { … }, { p: 'vec2', return: 'float' } )`:
/// 2D gradient noise, isotropic lobes like Perlin at value-noise cost, scaled
/// to about `[ -1, 1 ]`.
fn noise(p: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(None, vec![("p", Type::Vec2)], Type::F32, |args| {
                let p = &args[0];
                let i = to_const(None, floor(p.clone()));
                let f = to_const(None, fract(p.clone()));
                // quintic fade
                let u = to_const(
                    None,
                    f.mul(&f).mul(&f).mul(f.mul(f.mul(6.0).sub(15.0)).add(10.0)),
                );

                let a = dot(gradient(i.clone()), &f);
                let b = dot(gradient(i.add(vec2(1.0, 0.0))), f.sub(vec2(1.0, 0.0)));
                let c = dot(gradient(i.add(vec2(0.0, 1.0))), f.sub(vec2(0.0, 1.0)));
                let d = dot(gradient(i.add(vec2(1.0, 1.0))), f.sub(vec2(1.0, 1.0)));

                mix(mix(a, b, u.x()), mix(c, d, u.x()), u.y()).mul(1.6)
            })
        })
    });
    call(&def, vec![p])
}

/// `const hash = Fn( … )` inside `setup()`.
fn hash(i: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(None, vec![("i", Type::Vec2)], Type::F32, |args| {
                let p = to_var(None, fract(args[0].swizzle("xyx").mul(0.1031)));
                let add = p.add_assign(dot(p.clone(), p.swizzle("yzx").add(33.33)));

                block(vec![p.clone(), add], fract(p.x().add(p.y()).mul(p.z())))
            })
        })
    });
    call(&def, vec![i])
}

/// `const vnoise = Fn( … )` inside `setup()`: fast scalar value noise for
/// low-frequency macro weather modulation.
fn vnoise(p: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|cell| {
        cell.get(|| {
            shader_fn(None, vec![("p", Type::Vec2)], Type::F32, |args| {
                let p = &args[0];
                let i = to_const(None, floor(p.clone()));
                let f = to_const(None, fract(p.clone()));
                let u = to_const(None, f.mul(&f).mul(float(3.0).sub(f.mul(2.0))));

                let a = hash(i.clone());
                let b = hash(i.add(vec2(1.0, 0.0)));
                let c = hash(i.add(vec2(0.0, 1.0)));
                let d = hash(i.add(vec2(1.0, 1.0)));

                mix(mix(a, b, u.x()), mix(c, d, u.x()), u.y())
                    .mul(2.0)
                    .sub(1.0)
            })
        })
    });
    call(&def, vec![p])
}

/// `vec2( p.x * 0.8 + p.y * 0.6, p.y * 0.8 - p.x * 0.6 )`: the 3-4-5
/// Pythagorean rotation, which keeps the octaves off each other's grid.
fn rotate(p: &NodeRef) -> NodeRef {
    vec2_join(vec![
        p.x().mul(0.8).add(p.y().mul(0.6)),
        p.y().mul(0.8).sub(p.x().mul(0.6)),
    ])
}

/// `nextOctave( p, drift )`: advance one rotated FBM octave. `p` is read four
/// times, so a caller passes a variable.
fn next_octave(p: &NodeRef, drift: &NodeRef) -> NodeRef {
    rotate(p).mul(2.08).add(drift)
}

/// `vec3( 0.0, 0.0003, 0.00075 )`, added to every in-scattered radiance.
fn night_tint() -> NodeRef {
    vec3(0.0, 0.0003, 0.00075)
}

/// `new SkyNode( directionNode )` — the sky in a given direction, as drawn by
/// [`SkyMesh`]. It can be sampled by direction on its own, for example to
/// render an environment map:
///
/// ```no_run
/// # use three_rs::addons::objects::sky;
/// # use three_rs::materials::MeshBasicNodeMaterial;
/// # use three_rs::nodes::tsl::normal_world;
/// let sky_node = sky(normal_world());
/// sky_node.sun_position.set(vec![0.0, 0.1, -1.0]);
///
/// let mut material = MeshBasicNodeMaterial::new();
/// material.color_node = Some(sky_node.node());
/// ```
///
/// A clone shares the uniforms, as three's node reference does.
#[derive(Clone)]
pub struct SkyNode {
    node: NodeRef,
    /// The baked cloud noise, rendered the first time the sky is drawn.
    noise_texture: RttNode,
    /// `sky.turbidity` — the amount of haze, default `2`.
    ///
    /// Deprecated upstream since r188: multiply
    /// [`mie_coefficient`](Self::mie_coefficient) by `turbidity / 2` instead.
    pub turbidity: SettableValue,
    /// `sky.rayleigh` — the strength of Rayleigh scattering by air molecules,
    /// which makes the sky blue. Default `1`.
    pub rayleigh: SettableValue,
    /// `sky.mieCoefficient` — the strength of Mie scattering by aerosol
    /// particles, the glow around the sun. Default `0.005`.
    pub mie_coefficient: SettableValue,
    /// `sky.mieDirectionalG` — the directionality of Mie scattering: closer to
    /// `1` is a smaller, more concentrated halo. Default `0.8`.
    pub mie_directional_g: SettableValue,
    /// `sky.mieDirectionalGSpread` — how much more directional Mie scattering
    /// is for blue than for red: blue uses `mieDirectionalG` plus this, red
    /// `mieDirectionalG` minus it. Dust grains like those on Mars scatter
    /// blue into a tighter halo, which turns sunsets blue. Default `0`.
    pub mie_directional_g_spread: SettableValue,
    /// `sky.mieColor` — a linear RGB colour, the spectrum of the haze around
    /// the sun and along the horizon. Default Earth's, `( 0.451084, 0.681483,
    /// 1 )`.
    pub mie_color: SettableValue,
    /// `sky.mieAlbedo` — a linear RGB colour, the part of the light aerosol
    /// particles scatter instead of absorbing. Default white, `( 1, 1, 1 )`.
    pub mie_albedo: SettableValue,
    /// `sky.absorptionScale` — the strength of atmospheric absorption. Default
    /// `1`.
    pub absorption_scale: SettableValue,
    /// `sky.absorptionColor` — a linear RGB colour, the wavelengths absorbed
    /// along the path of the sunlight. Default Earth's ozone layer, `( 0.3125,
    /// 1, 0.04375 )`.
    pub absorption_color: SettableValue,
    /// `sky.sunPosition` — a `vec3`, default `( 0, 0, 0 )`. Only its
    /// direction reaches the shader.
    pub sun_position: SettableValue,
    /// `sky.sunSize` — the size of the sun disc relative to the sun seen from
    /// Earth. Default `1`.
    pub sun_size: SettableValue,
    /// `sky.cloudScale` — default `0.0002`.
    pub cloud_scale: SettableValue,
    /// `sky.cloudSpeed` — default `0.00002`.
    pub cloud_speed: SettableValue,
    /// `sky.cloudCoverage` — default `0.4`. At `0` the cloud branch is
    /// skipped.
    pub cloud_coverage: SettableValue,
    /// `sky.cloudDensity` — default `0.4`.
    pub cloud_density: SettableValue,
    /// `sky.cloudElevation` — default `0.5`.
    pub cloud_elevation: SettableValue,
    /// `sky.showSunDisc` — whether to render the solar disc, `1` (default)
    /// or `0`.
    ///
    /// Upstream declares it `uniform( 1 )`, a float, but a `UniformNode`
    /// takes its type from its value when the material is first built, and
    /// `webgpu_sky` assigns `true` before that: three's dump has it as a
    /// `bool` (`nodeUniformN : u32`, read as `bool( … )` and multiplied in as
    /// `f32( … )`). The port's uniform types are fixed at construction, so it
    /// is a `bool` here — the type the one page that sets it gives it. Any
    /// non-zero value is `true`.
    pub show_sun_disc: SettableValue,
}

/// `sky( directionNode )` — see [`SkyNode`].
pub fn sky(direction: impl Into<NodeRef>) -> SkyNode {
    SkyNode::new(direction)
}

impl From<&SkyNode> for NodeRef {
    fn from(sky: &SkyNode) -> NodeRef {
        sky.node()
    }
}

impl From<SkyNode> for NodeRef {
    fn from(sky: SkyNode) -> NodeRef {
        sky.node()
    }
}

/// The uniforms as nodes, for [`color_node`].
struct Uniforms {
    turbidity: NodeRef,
    rayleigh: NodeRef,
    mie_coefficient: NodeRef,
    mie_directional_g: NodeRef,
    mie_directional_g_spread: NodeRef,
    mie_color: NodeRef,
    mie_albedo: NodeRef,
    absorption_scale: NodeRef,
    absorption_color: NodeRef,
    sun_position: NodeRef,
    sun_size: NodeRef,
    cloud_scale: NodeRef,
    cloud_speed: NodeRef,
    cloud_coverage: NodeRef,
    cloud_density: NodeRef,
    cloud_elevation: NodeRef,
    show_sun_disc: NodeRef,
}

impl SkyNode {
    /// `new SkyNode( directionNode )`. The direction need not be normalized.
    pub fn new(direction: impl Into<NodeRef>) -> Self {
        let float_uniform = |value: f64| uniform_settable(Type::F32, vec![value]);
        let vec3_uniform = |x: f64, y: f64, z: f64| uniform_settable(Type::Vec3, vec![x, y, z]);

        let (turbidity, turbidity_cell) = float_uniform(2.0);
        let (rayleigh, rayleigh_cell) = float_uniform(1.0);
        let (mie_coefficient, mie_coefficient_cell) = float_uniform(0.005);
        let (mie_directional_g, mie_directional_g_cell) = float_uniform(0.8);
        let (mie_directional_g_spread, mie_directional_g_spread_cell) = float_uniform(0.0);
        let (mie_color, mie_color_cell) = vec3_uniform(0.451084, 0.681483, 1.0);
        let (mie_albedo, mie_albedo_cell) = vec3_uniform(1.0, 1.0, 1.0);
        let (absorption_scale, absorption_scale_cell) = float_uniform(1.0);
        let (absorption_color, absorption_color_cell) = vec3_uniform(0.3125, 1.0, 0.04375);
        let (sun_position, sun_position_cell) = vec3_uniform(0.0, 0.0, 0.0);
        let (sun_size, sun_size_cell) = float_uniform(1.0);
        let (cloud_scale, cloud_scale_cell) = float_uniform(0.0002);
        let (cloud_speed, cloud_speed_cell) = float_uniform(0.00002);
        let (cloud_coverage, cloud_coverage_cell) = float_uniform(0.4);
        let (cloud_density, cloud_density_cell) = float_uniform(0.4);
        let (cloud_elevation, cloud_elevation_cell) = float_uniform(0.5);
        let (show_sun_disc, show_sun_disc_cell) = uniform_settable(Type::Bool, vec![1.0]);

        // The clouds read their gradient noise from a tiling, mipmapped
        // texture. It is rendered once on the GPU, the first time the sky is
        // drawn.
        let noise_texture = RttNode::with_options(
            noise(uv().mul(f64::from(NOISE_CELLS))),
            Some((NOISE_SIZE, NOISE_SIZE)),
            RttOptions {
                red_format: true,
                depth_buffer: false,
                generate_mipmaps: true,
                min_filter: MinFilter::LinearMipmapLinear,
                mag_filter: TextureFilter::Linear,
                wrap_s: Wrapping::Repeat,
                wrap_t: Wrapping::Repeat,
                auto_update: false,
                ..RttOptions::default()
            },
        );

        let uniforms = Uniforms {
            turbidity,
            rayleigh,
            mie_coefficient,
            mie_directional_g,
            mie_directional_g_spread,
            mie_color,
            mie_albedo,
            absorption_scale,
            absorption_color,
            sun_position,
            sun_size,
            cloud_scale,
            cloud_speed,
            cloud_coverage,
            cloud_density,
            cloud_elevation,
            show_sun_disc,
        };
        let node = color_node(&uniforms, direction.into(), &noise_texture);

        Self {
            node: owned_by(node, noise_texture.clone()),
            noise_texture,
            turbidity: turbidity_cell,
            rayleigh: rayleigh_cell,
            mie_coefficient: mie_coefficient_cell,
            mie_directional_g: mie_directional_g_cell,
            mie_directional_g_spread: mie_directional_g_spread_cell,
            mie_color: mie_color_cell,
            mie_albedo: mie_albedo_cell,
            absorption_scale: absorption_scale_cell,
            absorption_color: absorption_color_cell,
            sun_position: sun_position_cell,
            sun_size: sun_size_cell,
            cloud_scale: cloud_scale_cell,
            cloud_speed: cloud_speed_cell,
            cloud_coverage: cloud_coverage_cell,
            cloud_density: cloud_density_cell,
            cloud_elevation: cloud_elevation_cell,
            show_sun_disc: show_sun_disc_cell,
        }
    }

    /// The `vec4` colour in the constructor's direction. It keeps the baked
    /// noise alive, so the [`SkyNode`] itself may be dropped.
    pub fn node(&self) -> NodeRef {
        self.node.clone()
    }

    /// `skyNode._noiseTexture`: private upstream, public here so a WGSL
    /// comparison can reach the quad's material.
    pub fn noise_texture(&self) -> &RttNode {
        &self.noise_texture
    }
}

/// `SkyNode.setup()`.
///
/// Every `to_const` below is a temporary three's builder makes a `let` of
/// because the node is read more than once (`docs/nodes.md` §8,
/// "Usage-promoted temps"); the JS has none.
fn color_node(u: &Uniforms, direction_node: NodeRef, noise_texture: &RttNode) -> NodeRef {
    // The angle covered by one pixel at the centre of the view, and the view
    // direction, to pick the mipmap level of the cloud noise.
    let pixel_angle = uniform_render(UniformSource::CameraPixelAngle, Type::F32);
    let camera_direction = uniform_render(UniformSource::CameraDirection, Type::Vec3);

    //
    // vertex stage
    //

    // wavelength of used primaries, according to preetham
    // this pre-calculation replaces older TotalRayleigh(vec3 lambda) function:
    // (8.0 * pow(pi, 3.0) * pow(pow(n, 2.0) - 1.0, 2.0) * (6.0 + 3.0 * pn)) /
    // (3.0 * N * pow(lambda, vec3(4.0)) * (6.0 - 7.0 * pn))
    let total_rayleigh = vec3(
        5.804542996261093E-6,
        1.3562911419845635E-5,
        3.0265902468824876E-5,
    );

    // mie stuff
    // K coefficient for the primaries
    // MieConst = pi * pow( ( 2.0 * pi ) / lambda, vec3( v - 2.0 ) ) * K
    let mie_const = float(4.0790479543861094E14);

    // earth shadow hack
    // cutoffAngle = pi / 1.95;
    let cutoff_angle = float(1.6110731556870734);
    let steepness = float(1.5);
    let ee = float(1000.0);

    // varying sun position
    let sun_direction = to_const(None, u.sun_position.normalize());
    let v_sun_direction = to_varying(None, sun_direction.clone());

    // varying sun intensity
    let angle = sun_direction.y();
    let zenith_angle_cos = angle.clamp(-1.0, 1.0);
    let sun_intensity = ee.mul(max(
        0.0,
        float(1.0).sub(exp(cutoff_angle
            .sub(zenith_angle_cos.acos())
            .div(steepness)
            .negate())),
    ));

    // stratospheric ozone (Chappuis band) absorption along incoming sun path
    let sun_cos = to_const(None, max(0.0, angle.clone()));
    let sun_ozone_air_mass = float(1.0).div(sun_cos.mul(&sun_cos).add(0.004).sqrt());
    let ozone_extinction = u.absorption_color.mul(u.absorption_scale.mul(0.016));
    let v_sun_e = to_varying(
        None,
        exp(ozone_extinction.mul(sun_ozone_air_mass).negate()).mul(sun_intensity),
    );

    // sun fade
    let sunfade = float(1.0).sub(float(1.0).sub(exp(sun_direction.y())).clamp(0.0, 1.0));

    // varying vBetaR
    let rayleigh_coefficient = max(0.0, u.rayleigh.sub(float(1.0).sub(sunfade)));
    let beta_r = to_const(None, total_rayleigh.mul(rayleigh_coefficient));

    // extinction (absorption + out scattering)
    // rayleigh coefficients
    let v_beta_r = to_varying(None, beta_r.clone());

    // varying vBetaM, the aerosols scatter mieAlbedo of the light they
    // extinguish
    let concentration = float(0.2).mul(&u.turbidity).mul(10E-18);
    let total_mie = float(0.434).mul(concentration).mul(mie_const);
    let beta_m_ext = to_const(None, total_mie.mul(&u.mie_coefficient).mul(&u.mie_color));
    let beta_m = beta_m_ext.mul(&u.mie_albedo);

    let v_beta_m = to_varying(None, beta_m);
    let v_beta_m_ext = to_varying(None, beta_m_ext.clone());

    // sun-path transmittance through lower troposphere to cloud altitude
    // (~2km)
    let sun_cloud_cos = to_const(None, max(0.0, angle.add(0.03)));
    let sun_cloud_air_mass =
        float(2.0).div(sun_cloud_cos.add(sun_cloud_cos.mul(&sun_cloud_cos).add(0.012).sqrt()));
    let v_sun_fex = to_varying(
        None,
        exp(beta_r
            .mul(4600.0)
            .add(beta_m_ext.mul(190.0))
            .mul(sun_cloud_air_mass)
            .negate()),
    );

    //
    // fragment stage
    //

    // optical length at zenith for molecules
    let rayleigh_zenith_length = float(8.4E3);
    let mie_zenith_length = float(1.25E3);
    // angular radius of the sun disc in radians
    let sun_angular_radius = float(0.009308389071322325);

    // 3.0 / ( 16.0 * pi )
    let three_over_sixteenpi = float(0.05968310365946075);
    // 1.0 / ( 4.0 * pi )
    let one_over_fourpi = float(0.07957747154594767);

    let direction = to_const(None, direction_node.normalize());

    // optical length (rational Kasten-Young air mass fit, <0.06% error on
    // [0, 1])
    let cos_zenith = to_const(None, max(0.0, direction.y()));
    let inverse = to_const(
        None,
        float(1.0).div(
            cos_zenith
                .add(float(0.02739).div(cos_zenith.mul(cos_zenith.mul(26.0).add(18.6)).add(1.0))),
        ),
    );
    let s_r = to_const(None, rayleigh_zenith_length.mul(&inverse));
    let s_m = to_const(None, mie_zenith_length.mul(&inverse));

    // combined extinction factor
    let fex = to_const(
        None,
        exp(v_beta_r.mul(&s_r).add(v_beta_m_ext.mul(&s_m)).negate()),
    );

    // in scattering
    let cos_theta = to_const(None, dot(&direction, &v_sun_direction));
    let horizon_mask = smoothstep(-0.15, 0.0, direction.y());

    // betaRTheta
    let c = to_const(None, cos_theta.mul(horizon_mask).mul(0.5).add(0.5));
    let r_phase = three_over_sixteenpi.mul(float(1.0).add(c.mul(&c)));
    let beta_r_theta = v_beta_r.mul(r_phase);

    // betaMTheta
    // shorter wavelengths can scatter more strongly forward
    let g = to_const(
        None,
        u.mie_directional_g
            .add(u.mie_directional_g_spread.mul(vec3(-1.0, 0.0, 1.0)))
            .clamp(-0.99, 0.99),
    );
    let g2 = to_const(None, g.mul(&g));
    let inv_sqrt = to_const(
        None,
        inverse_sqrt(max(
            vec3s(1e-4),
            float(1.0).sub(float(2.0).mul(&g).mul(&cos_theta)).add(&g2),
        )),
    );
    let m_phase = one_over_fourpi
        .mul(float(1.0).sub(&g2))
        .mul(inv_sqrt.mul(&inv_sqrt).mul(&inv_sqrt))
        .mul(smoothstep(-0.06, 0.0, direction.y()));
    let beta_m_theta = v_beta_m.mul(m_phase);

    let beta_scat_over_ext = to_const(
        None,
        beta_r_theta
            .add(beta_m_theta)
            .div(v_beta_r.add(&v_beta_m_ext)),
    );
    let lin_base = to_const(
        None,
        max(
            vec3s(0.0),
            v_sun_e.mul(&beta_scat_over_ext).mul(float(1.0).sub(&fex)),
        ),
    );
    let lin = to_var(None, lin_base.mul(lin_base.sqrt()));
    let sun_horizon = to_const(None, float(1.0).sub(v_sun_direction.y()).clamp(0.0, 1.0));
    let sun_horizon2 = to_const(None, sun_horizon.mul(&sun_horizon));
    let lin_mul = lin.mul_assign(mix(
        vec3s(1.0),
        max(vec3s(0.0), v_sun_e.mul(&beta_scat_over_ext).mul(&fex)).sqrt(),
        sun_horizon2.mul(&sun_horizon2).mul(&sun_horizon),
    ));

    // nightsky
    let l0 = vec3s(0.1).mul(&fex);

    // composition + solar disc with photospheric limb darkening: a linear law
    // per channel ( u ~ 0.54, 0.62, 0.73 ), normalized so the disc keeps its
    // average color
    // small angles: 1 - cos( x ) = x * x / 2
    let sun_radius = to_const(None, sun_angular_radius.mul(&u.sun_size));
    let mu2 = to_const(
        None,
        float(1.0)
            .sub(
                float(1.0)
                    .sub(&cos_theta)
                    .mul(2.0)
                    .div(sun_radius.mul(&sun_radius)),
            )
            .clamp(0.0, 1.0),
    );
    let mu = mu2.sqrt();
    let sundisc = smoothstep(0.0, 0.1, &mu2)
        .mul(vec3(0.561, 0.479, 0.3568).add(vec3(0.6585, 0.7815, 0.9648).mul(mu)))
        .mul(&u.show_sun_disc)
        .mul(smoothstep(-0.002, 0.002, direction.y()));
    let sundisc_color = min_of(v_sun_e.mul(&fex), 80.0).mul(760.0).mul(sundisc);

    let sky_inscatter = to_var(None, lin.mul(0.04).add(night_tint()));
    let tex_color = to_var(None, sky_inscatter.add(l0.mul(0.04)).add(sundisc_color));

    // gradient noise baked into a tiling texture; level picks the mipmap that
    // fits the pixel footprint
    let sample_noise = |p: &NodeRef, level: NodeRef| {
        noise_texture.sample_level(p.div(f64::from(NOISE_CELLS)), level)
    };

    // Volumetric Cloud Slab
    let clouds = {
        // Intersect view ray with base and top of a curved planetary cloud slab
        let elevation = to_const(None, mix(1.0, 0.1, &u.cloud_elevation));
        let slab_thickness = mix(0.45, 1.0, smoothstep(0.02, 0.20, direction.y())).mul(0.26);
        let shell_base = to_const(
            None,
            float(2.0).div(
                direction
                    .y()
                    .mul(direction.y())
                    .add(0.015)
                    .sqrt()
                    .add(direction.y()),
            ),
        );
        let top_scale = to_const(None, float(1.0).add(slab_thickness));
        let shell_top = top_scale.mul(2.0).div(
            direction
                .y()
                .mul(direction.y())
                .add(float(0.015).mul(&top_scale))
                .sqrt()
                .add(direction.y()),
        );

        let drift_uv = to_const(None, time().mul(&u.cloud_speed).to_vec2());
        let uv_base = to_const(
            None,
            direction
                .xz()
                .mul(shell_base.div(&elevation))
                .mul(&u.cloud_scale)
                .add(&drift_uv),
        );
        let uv_top = to_const(
            None,
            direction
                .xz()
                .mul(shell_top.div(&elevation))
                .mul(&u.cloud_scale)
                .add(&drift_uv)
                .add(vec2(0.75, 0.3).mul(&u.cloud_scale)),
        );

        // mipmap level of the cloud noise, from the footprint of one pixel on
        // the cloud layer: the larger of the tangential and radial rates at
        // which the shell coordinates change with view angle
        let shell = direction.y().mul(direction.y()).add(0.015).sqrt();
        let tangential_rate = to_const(None, shell_base.mul(0.5));
        let radial_rate = direction.y().mul(&tangential_rate).add(
            float(1.0)
                .sub(direction.y().mul(direction.y()))
                .mul(&tangential_rate)
                .mul(&tangential_rate)
                .mul(direction.y().div(shell).add(1.0)),
        );
        let footprint = pixel_angle
            .mul(max(dot(&direction, camera_direction), 0.05))
            .mul(max(&tangential_rate, radial_rate));
        let noise_level = to_var(
            None,
            log2(
                footprint
                    .mul(&u.cloud_scale)
                    .mul(1200.0 * f64::from(NOISE_SIZE) / f64::from(NOISE_CELLS))
                    .div(&elevation)
                    .add(1e-8),
            ),
        );

        let evolve = to_const(None, time().mul(&u.cloud_speed).mul(200.0));
        let cov_env = to_const(
            None,
            u.cloud_coverage.mul(float(1.0).sub(&u.cloud_coverage)),
        );
        let min_threshold = float(1.0).sub(min_of(1.0, u.cloud_coverage.add(cov_env.mul(0.75))));

        // Evaluate 2-octave macro field at slab base first to reject clear sky
        // in 2 noise calls
        let p_base = to_var(None, uv_base.mul(600.0));
        let macro_base = to_var(None, sample_noise(&p_base, noise_level.clone()).mul(0.55));
        let p_base_next = p_base.assign(next_octave(&p_base, &evolve));
        let macro_base_next = macro_base.assign(
            macro_base
                .add(sample_noise(&p_base, noise_level.add(OCTAVE_LEVEL)).mul(0.275))
                .mul(0.72)
                .add(0.5),
        );

        // Subtle large-scale weather modulation for natural cloud banks and
        // storm breaks
        let local_cov = to_var(None, u.cloud_coverage.clone());
        let modulate = if_then(cov_env.greater_than(0.005), {
            let weather = vnoise(uv_base.add(&uv_top).mul(75.0).add(vec2(2.1, 1.3)));
            vec![local_cov.assign(
                u.cloud_coverage
                    .add(weather.mul(&cov_env).mul(0.65))
                    .clamp(0.0, 1.0),
            )]
        });
        let threshold = to_const(None, float(1.0).sub(&local_cov));

        let p_top = to_var(None, uv_top.mul(600.0));
        let macro_top = to_var(None, sample_noise(&p_top, noise_level.clone()).mul(0.55));
        let p_top_next = p_top.assign(next_octave(&p_top, &evolve));
        let macro_top_next = macro_top.assign(
            macro_top
                .add(sample_noise(&p_top, noise_level.add(OCTAVE_LEVEL)).mul(0.275))
                .mul(0.72)
                .add(0.5),
        );

        // Estimate smooth front-surface hit height to sample turret & billow
        // detail once in 3D
        let base_hit = smoothstep(threshold.sub(0.12), threshold.add(0.18), &macro_base);
        let slope_diff = to_const(None, macro_top.sub(&macro_base));
        let h_peak = float(0.5)
            .add(slope_diff.mul(0.45).div(slope_diff.abs().add(0.12)))
            .clamp(0.15, 0.82);
        let h_probe = mix(h_peak, 0.18, base_hit.mul(0.80));

        let p_hit_from = to_const(None, mix(&p_base, &p_top, h_probe));
        let p_hit = to_var(None, next_octave(&p_hit_from, &evolve));
        let n3 = to_var(
            None,
            sample_noise(&p_hit, noise_level.add(2.0 * OCTAVE_LEVEL)),
        );
        let p_hit_next = p_hit.assign(next_octave(&p_hit, &evolve));
        let n4 = to_var(
            None,
            sample_noise(&p_hit, noise_level.add(3.0 * OCTAVE_LEVEL)),
        );

        // Feathery fractal wisps at fringes, transitioning to cauliflower
        // billows on cumulus bodies
        let detail_fade = to_var(None, smoothstep(0.025, 0.24, direction.y()));
        let micro = to_var(None, float(0.0));
        let mid_max = to_var(
            None,
            max(&macro_base, &macro_top)
                .add(n3.mul(0.12))
                .add(n4.mul(0.06).mul(&detail_fade)),
        );

        let detail = if_then(
            detail_fade
                .greater_than(0.01)
                .and(mid_max.add(0.10).greater_than(&threshold)),
            {
                let next = p_hit.assign(next_octave(&p_hit, &evolve));
                let n5 = to_var(
                    None,
                    sample_noise(&p_hit, noise_level.add(4.0 * OCTAVE_LEVEL)),
                );
                let ep = rotate(&p_hit).mul(2.15).sub(evolve.mul(0.7));
                // ep is scaled by 2.15, log2( 2.15 ) = 1.1043
                let n6 = to_var(
                    None,
                    sample_noise(&ep, noise_level.add(4.0 * OCTAVE_LEVEL + 1.1043)),
                );

                let wispy = n5.mul(0.65).add(n6.mul(0.35));
                let billow = n5
                    .abs()
                    .mul(0.66)
                    .add(n6.abs().mul(0.34))
                    .sub(0.46)
                    .mul(1.45);
                let body_mask = smoothstep(threshold.sub(0.01), threshold.add(0.15), &mid_max);
                let assign = micro.assign(mix(wispy.mul(0.09), billow.mul(0.16), body_mask));
                vec![next, n5, n6, assign]
            },
        );

        let sculpt = to_var(
            None,
            n3.mul(0.12).add(n4.mul(0.06).add(&micro).mul(&detail_fade)),
        );
        let field_base = to_var(
            None,
            macro_base
                .add(sculpt.mul(mix(0.90, 0.60, macro_base.clamp(0.0, 1.0))))
                .clamp(0.0, 1.0),
        );
        let field_top = to_var(
            None,
            macro_top
                .add(sculpt.mul(mix(1.20, 0.80, macro_top.clamp(0.0, 1.0))))
                .clamp(0.0, 1.0),
        );

        let depth_norm = to_temp(max(0.18, float(0.88).sub(threshold.mul(0.88))));
        let path_stretch = float(1.0).div(max(direction.y(), 0.28));
        let step_sigma = to_temp(
            u.cloud_density
                .mul(22.0 / 4.0)
                .mul(mix(1.0, path_stretch, 0.55)),
        );

        let vis = to_var(None, float(1.0));
        let density_sum = to_var(None, float(0.0));
        let accum_h = to_var(None, float(0.0));
        let accum_tower = to_var(None, float(0.0));
        let accum_field = to_var(None, float(0.0));

        // Branchless 4-step slab integration (zero noise, sqrt, or exp inside
        // loop)
        let integrate = loop_n("i", 4.into(), |i| {
            let h = to_var(None, i.to_float().add(0.5).mul(0.25));
            let col_noise = to_var(None, mix(&field_base, &field_top, &h));
            let col_clamped = to_var(
                None,
                col_noise.sub(&threshold).div(&depth_norm).clamp(0.0, 1.0),
            );
            let tower_height = to_var(
                None,
                col_clamped
                    .mul(2.25)
                    .div(float(1.0).add(col_clamped.mul(1.25))),
            );

            let base_shape = smoothstep(0.0, 0.13, &h);
            let crown_cap = smoothstep(0.0, 0.32, tower_height.sub(&h).add(0.07));
            let local_density = to_var(
                None,
                col_clamped
                    .mul(float(0.45).add(base_shape.mul(0.75)))
                    .mul(crown_cap),
            );

            let x = to_var(None, local_density.mul(&step_sigma));
            let step_trans = to_var(
                None,
                float(1.0).div(float(1.0).add(x.add(x.mul(&x).mul(0.5)))),
            );
            let w = to_var(None, vis.mul(float(1.0).sub(&step_trans)));
            vec![
                h.clone(),
                col_noise.clone(),
                col_clamped,
                tower_height.clone(),
                local_density.clone(),
                x,
                step_trans.clone(),
                w.clone(),
                accum_h.add_assign(w.mul(&h)),
                accum_tower.add_assign(w.mul(&tower_height)),
                accum_field.add_assign(w.mul(&col_noise)),
                vis.mul_assign(&step_trans),
                density_sum.add_assign(&local_density),
            ]
        });

        let horizon_fade = smoothstep(
            0.0,
            float(0.015).add(float(0.03).mul(&u.cloud_elevation)),
            direction.y(),
        );
        let alpha = to_const(
            None,
            float(1.0)
                .sub(exp(density_sum.mul(&step_sigma).negate()))
                .mul(horizon_fade),
        );

        let shade = {
            let inv_w = to_const(None, float(1.0).div(max(float(1.0).sub(&vis), 1e-4)));
            let h_eff = to_const(None, accum_h.mul(&inv_w));
            let tower_eff = accum_tower.mul(&inv_w);
            let field_eff = accum_field.mul(&inv_w);

            // Project from 3D scattering point toward the sun for turret &
            // belly self-shadowing
            let uv_hit = mix(&uv_base, &uv_top, &h_eff);
            let sun_dist = mix(0.95, 0.50, max(0.0, v_sun_direction.y()))
                .mul(float(1.15).sub(h_eff.mul(0.50)));
            let sun_step = v_sun_direction
                .xz()
                .mul(sun_dist.div(&elevation).mul(&u.cloud_scale));

            // `cloudShadow( uv, drift, level )`: 2-octave turret field for
            // directional sun self-shadowing
            let shadow_p = to_var(None, uv_hit.add(sun_step).mul(600.0));
            let shadow_base = to_var(None, sample_noise(&shadow_p, noise_level.clone()).mul(0.58));
            let shadow_p_next = shadow_p.assign(next_octave(&shadow_p, &evolve));
            let shadow_base_next = shadow_base
                .add_assign(sample_noise(&shadow_p, noise_level.add(OCTAVE_LEVEL)).mul(0.32));

            let sun_raw = to_var(None, shadow_base.mul(0.72).add(0.5));
            let sun_col_depth = to_var(
                None,
                sun_raw.sub(&threshold).div(&depth_norm).clamp(0.0, 1.0),
            );
            let sun_tower = sun_col_depth
                .mul(2.25)
                .div(float(1.0).add(sun_col_depth.mul(1.25)));

            let sun_rise = max(0.0, v_sun_direction.y()).mul(0.26);
            let shadow_3d = max(0.0, sun_tower.sub(h_eff.add(sun_rise)));
            let slope_shadow = max(0.0, sun_raw.sub(field_eff));
            let overhead_depth = to_const(None, max(0.0, tower_eff.sub(&h_eff)));
            let density_ext = u
                .cloud_density
                .mul(float(0.70).add(u.cloud_density.mul(1.30)));
            let tau = to_const(
                None,
                density_ext.mul(
                    shadow_3d
                        .mul(3.8)
                        .add(slope_shadow.mul(6.0))
                        .add(overhead_depth.mul(mix(0.8, 3.0, max(0.0, v_sun_direction.y()))))
                        .add(sun_col_depth.mul(0.8)),
                ),
            );

            // Dual-lobe Henyey-Greenstein phase + Beer-powder multiple
            // scattering
            let fwd_inv = to_const(None, inverse_sqrt(float(1.5184).sub(cos_theta.mul(1.44))));
            let hg_fwd = min_of(fwd_inv.mul(&fwd_inv).mul(&fwd_inv).mul(0.4816), 4.5);
            let back_inv = to_const(None, inverse_sqrt(float(1.0625).add(cos_theta.mul(0.5))));
            let hg_back = back_inv.mul(&back_inv).mul(&back_inv).mul(0.9375);
            let phase = to_const(None, mix(hg_back, hg_fwd, 0.6));

            let opt_depth = density_sum.mul(&step_sigma);
            let powder = mix(
                float(1.0).sub(exp(opt_depth.mul(-1.3)).mul(0.36)),
                1.0,
                max(0.0, &cos_theta),
            );
            // direct sunlight fades exponentially with depth; multiply
            // scattered sunlight fades with the slower two-stream law, which
            // keeps thick clouds gray
            let scatter = exp(tau.negate()).mul(&phase).mul(powder).add(
                float(0.48)
                    .div(tau.mul(0.32).add(1.0))
                    .mul(mix(1.0, min_of(&phase, 1.3), 0.28)),
            );

            // Attenuate overhead sky ambient through column above hEff to
            // shade flat cloud bases
            let day_factor = max(smoothstep(-0.1, 0.02, v_sun_direction.y()), 0.03);
            let sun_color = v_sun_e.mul(&v_sun_fex).mul(mix(
                0.011,
                0.028,
                smoothstep(0.0, 0.5, v_sun_direction.y()),
            ));
            let ambient_scat = v_beta_r
                .mul(three_over_sixteenpi.mul(1.5))
                .add(v_beta_m.mul(&one_over_fourpi))
                .div(v_beta_r.add(&v_beta_m_ext));
            let ambient_base = to_const(
                None,
                max(
                    vec3s(0.0),
                    v_sun_e.mul(ambient_scat).mul(float(1.0).sub(&fex)),
                ),
            );
            let sky_ambient_top = ambient_base
                .mul(ambient_base.sqrt())
                .mul(0.04)
                .add(night_tint());

            let base_albedo = to_const(None, mix(0.42, 0.20, &u.cloud_density));
            let sky_access = exp(overhead_depth
                .mul(float(0.65).add(u.cloud_density.mul(1.65)))
                .negate());
            let height_bounce = base_albedo.add(
                float(1.08)
                    .sub(&base_albedo)
                    .mul(sky_access)
                    .mul(mix(0.72, 1.0, &h_eff)),
            );
            let cloud_color = sky_ambient_top
                .mul(height_bounce)
                .add(sun_color.mul(scatter))
                .mul(day_factor);

            // Composite through sub-cloud airlight while occluding solar disc
            // and nightsky behind clouds
            let air_fraction = to_const(None, mix(0.35, 0.08, &u.cloud_elevation));
            let cloud_optical_depth = dot(
                v_beta_r.mul(&s_r).mul(&air_fraction).add(
                    v_beta_m_ext
                        .mul(&s_m)
                        .mul(min_of(1.0, air_fraction.mul(2.5))),
                ),
                vec3(0.2126, 0.7152, 0.0722),
            );
            let cloud_transmittance = exp(cloud_optical_depth.negate());
            let aerial_cloud = mix(&sky_inscatter, cloud_color, cloud_transmittance);
            let composite = tex_color.assign(mix(&tex_color, aerial_cloud, &alpha));

            if_then(
                alpha.greater_than(0.001),
                vec![
                    shadow_p,
                    shadow_base,
                    shadow_p_next,
                    shadow_base_next,
                    sun_raw,
                    sun_col_depth,
                    composite,
                ],
            )
        };

        let march = if_then(
            max(&field_base, &field_top).greater_than(&threshold),
            vec![
                vis,
                density_sum,
                accum_h,
                accum_tower,
                accum_field,
                integrate,
                shade,
            ],
        );
        let probe = if_then(
            max(&macro_base, &macro_top)
                .add(0.24)
                .greater_than(&threshold),
            vec![
                p_hit,
                n3,
                p_hit_next,
                n4,
                detail_fade,
                micro,
                mid_max,
                detail,
                sculpt,
                field_base,
                field_top,
                march,
            ],
        );
        let covered = if_then(
            local_cov
                .greater_than(0.005)
                .and(macro_base.add(0.34).greater_than(&threshold)),
            vec![p_top, macro_top, p_top_next, macro_top_next, probe],
        );
        let possible = if_then(
            macro_base.add(0.34).greater_than(min_threshold),
            vec![local_cov, modulate, covered],
        );

        if_then(
            direction
                .y()
                .greater_than(0.0)
                .and(u.cloud_coverage.greater_than(0.0)),
            vec![
                noise_level,
                p_base,
                macro_base,
                p_base_next,
                macro_base_next,
                possible,
            ],
        )
    };

    block(
        vec![lin, lin_mul, sky_inscatter, tex_color.clone(), clouds],
        vec4_join(vec![tex_color, float(1.0)]),
    )
}

/// `new SkyMesh()` — a skydome for scene backgrounds, after [A Practical
/// Analytic Model for Daylight](https://www.researchgate.net/publication/220720443_A_Practical_Analytic_Model_for_Daylight)
/// (Preetham et al.).
///
/// Scale [`SkyMesh::mesh`] up to enclose the scene (`sky.scale.setScalar(
/// 10000 )`) and add it; the vertex stage writes every fragment at the far
/// plane, so the box never occludes anything.
///
/// It can be useful to hide the sun disc when generating an environment map
/// to avoid artifacts: set [`show_sun_disc`](SkyNode::show_sun_disc) to `0`
/// before rendering the map and back to `1` before rendering the sky box.
///
/// The uniforms are [`sky_node`](Self::sky_node)'s, and the mesh dereferences
/// to it: upstream copies the same references onto the mesh, so
/// `sky.rayleigh` is `sky.sky_node.rayleigh`.
pub struct SkyMesh {
    /// The `Mesh` itself: a `BoxGeometry( 1, 1, 1 )` with the sky material.
    pub mesh: ObjectRef,
    /// `sky.skyNode` — the sky in the direction of the box's fragments.
    pub sky_node: SkyNode,
}

impl std::ops::Deref for SkyMesh {
    type Target = SkyNode;

    fn deref(&self) -> &SkyNode {
        &self.sky_node
    }
}

impl SkyMesh {
    /// `new SkyMesh()`.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let sky_node = SkyNode::new(position_world().sub(camera_position()));

        // A bare `NodeMaterial` is unlit with no `colorNode` of its own, which
        // `MeshBasicNodeMaterial` is with its defaults.
        let mut material = MeshBasicNodeMaterial::new();
        material.side = Side::Back;
        material.depth_write = false;
        material.fog = false;
        material.vertex_node =
            Some({
                let position = model_view_projection();
                // `position.z.assign( reversedDepthBuffer === true ? 0 :
                // position.w )`, camera.far.
                let far =
                    {
                        let position = position.clone();
                        by_depth_direction(Type::F32, move |reversed| {
                            if reversed {
                                float(0.0)
                            } else {
                                position.w()
                            }
                        })
                    };
                let set_far = position.z().assign(far);
                block(vec![set_far], position)
            });
        material.color_node = Some(sky_node.node());

        let mesh = Mesh::new(Rc::new(box_geometry(1.0, 1.0, 1.0, 1, 1, 1)), material);
        if let Some(mesh) = mesh.borrow_mut().payload.mesh_mut() {
            mesh.is_sky_mesh = true;
        }

        Self { mesh, sky_node }
    }
}
