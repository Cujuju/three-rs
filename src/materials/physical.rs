//! Port of `three.js/src/nodes/functions/PhysicalLightingModel.js` and the
//! BSDF functions it reaches: `BRDF_GGX` (`F_Schlick` × `V_GGX_SmithCorrelated`
//! × `D_GGX`, or the anisotropic pair), `BRDF_Lambert`, `EnvironmentBRDF_MultiScattering`, `DFGLUT` and the
//! thin-film block (`evalIridescence`, `evalSensitivity`).
//!
//! Every statement is read off the rung-8 dumps of `webgpu_lights_physical`
//! (`handoff/scouts/rung8/MeshStandardMaterial_1{7,8,9}`,`_20`); the node graph
//! here is arranged to emit that arithmetic in that order. `docs/nodes.md` §8
//! lists where the emitted text differs (temp names, a few hoisted zero
//! initialisers) without changing a value.

use std::rc::Rc;

use super::dfg_lut::dfg_lut;
use super::environment::{reflect_vector_of_roughness, retro_vector_of_roughness};
use super::phong::{self, DirectTarget, LightDesc};
use super::transmission;
use super::{MaterialKind, MeshBasicNodeMaterial};
use crate::lights::LtcPair;
use crate::nodes::node::{FnDef, Lazy, Type};
use crate::nodes::tsl::*;
use crate::nodes::NodeRef;

/// `1 / π`.
pub(crate) const RECIPROCAL_PI: f64 = std::f64::consts::FRAC_1_PI;

// ---------------------------------------------------------------------------
// material functions
// ---------------------------------------------------------------------------

/// `getGeometryRoughness()` — `max3( max( abs( dFdx( normalViewGeometry ) ),
/// abs( dFdy( normalViewGeometry ) ) ) )`, with `dFdy`'s sign flip inside
/// `dpdy()`.
/// `has_normal` is `builder.geometry.hasAttribute( 'normal' )`: with no normal
/// attribute the function returns `float( 0 )` outright, and the derivative
/// pair is never emitted. `webgpu_deferred`'s resolve quad is the first
/// geometry on the ladder that has none, and its dump reads
/// `min( ( max( nodeVar4.w, 0.045 ) + 0.0 ), 1.0 )`.
pub fn geometry_roughness(has_normal: bool) -> NodeRef {
    if !has_normal {
        return float(0.0);
    }
    let d = max(
        abs(dpdx(normal_view_geometry())),
        abs(dpdy(normal_view_geometry())),
    );
    max(max(d.x(), d.y()), d.z())
}

/// `getRoughness( { roughness } )` — `min( max( roughness, 0.045 ) +
/// geometryRoughness, 1.0 )`. "Minimum roughness, so even a perfect mirror
/// samples a prefiltered level of the environment map" — Filament's desktop
/// `MIN_PERCEPTUAL_ROUGHNESS`, which three.js restored in b745e6c (#34645)
/// after r186's 0.0525.
pub fn get_roughness(roughness: NodeRef, has_normal: bool) -> NodeRef {
    max(roughness, float(0.045))
        .add(geometry_roughness(has_normal))
        .min(float(1.0))
}

// ---------------------------------------------------------------------------
// BSDF
// ---------------------------------------------------------------------------

/// `V_GGX_SmithCorrelated( { alpha, dotNL, dotNV } )`, emitted as a real WGSL
/// `fn` because three.js gives it a layout.
fn v_ggx_smith_correlated() -> Rc<FnDef> {
    thread_local! { static CELL: crate::nodes::node::Lazy<Rc<FnDef>> = const { crate::nodes::node::Lazy::new() }; }
    CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![
                    ("alpha", Type::F32),
                    ("dotNL", Type::F32),
                    ("dotNV", Type::F32),
                ],
                Type::F32,
                |args| {
                    let (alpha, dot_nl, dot_nv) =
                        (args[0].clone(), args[1].clone(), args[2].clone());
                    let a2 = alpha.clone().mul(alpha);
                    let gv = dot_nl.clone().mul(
                        a2.clone()
                            .add(
                                float(1.0)
                                    .sub(a2.clone())
                                    .mul(dot_nv.clone().mul(dot_nv.clone())),
                            )
                            .sqrt(),
                    );
                    let gl = dot_nv.mul(
                        a2.clone()
                            .add(float(1.0).sub(a2).mul(dot_nl.clone().mul(dot_nl)))
                            .sqrt(),
                    );
                    // `EPSILON` is 1e-6.
                    float(0.5).div(max(gv.add(gl), float(0.000001)))
                },
            )
        })
    })
}

/// `D_GGX( { alpha, dotNH } )`.
fn d_ggx() -> Rc<FnDef> {
    thread_local! { static CELL: crate::nodes::node::Lazy<Rc<FnDef>> = const { crate::nodes::node::Lazy::new() }; }
    CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![("alpha", Type::F32), ("dotNH", Type::F32)],
                Type::F32,
                |args| {
                    let (alpha, dot_nh) = (args[0].clone(), args[1].clone());
                    let a2 = alpha.clone().mul(alpha);
                    let denom =
                        float(1.0).sub(dot_nh.clone().mul(dot_nh).mul(float(1.0).sub(a2.clone())));
                    a2.div(denom.clone().mul(denom)).mul(RECIPROCAL_PI)
                },
            )
        })
    })
}

/// `BRDF_GGX( { lightDirection, f0, f90, roughness } )` — the isotropic,
/// non-iridescent path, with the default `normalView` and the material's own
/// `roughness`.
pub fn brdf_ggx(light_direction: NodeRef, f0: NodeRef, f90: NodeRef) -> NodeRef {
    Ggx::new(light_direction, f0, f90).build()
}

/// `BRDF_GGX`'s parameters, with three's defaults from [`Ggx::new`].
struct Ggx {
    light_direction: NodeRef,
    /// The retroreflective lobe is seen from the mirrored direction.
    view_direction: NodeRef,
    f0: NodeRef,
    f90: NodeRef,
    roughness: NodeRef,
    /// The clearcoat layer has a normal of its own.
    normal: NodeRef,
    /// `f` under `USE_IRIDESCENCE`, which the Schlick Fresnel is blended
    /// towards by `Iridescence`. No graded page reaches the blend:
    /// `webgpu_loader_gltf_iridescence` has no light (`docs/nodes.md` §95).
    iridescence_fresnel: Option<NodeRef>,
    /// `USE_ANISOTROPY`: stretch the lobe along `AnisotropyT` by `AlphaT`.
    anisotropic: bool,
}

impl Ggx {
    fn new(light_direction: NodeRef, f0: NodeRef, f90: NodeRef) -> Self {
        Ggx {
            light_direction,
            view_direction: position_view_direction(),
            f0,
            f90,
            roughness: roughness(),
            normal: normal_view(),
            iridescence_fresnel: None,
            anisotropic: false,
        }
    }

    fn build(self) -> NodeRef {
        let (light, view, normal) = (self.light_direction, self.view_direction, self.normal);
        // `roughness.max( 0.045 ).pow2()` — UE4's alpha, over the floor
        // "punctual lights need a minimum roughness to show a highlight".
        let floored = max(self.roughness, float(0.045));
        let alpha = floored.clone().mul(floored);

        let half_dir = light.clone().add(view.clone()).normalize();

        let dot_nl = normal.clone().dot(light.clone()).clamp(0.0, 1.0);
        let dot_nv = normal.clone().dot(view.clone()).clamp(0.0, 1.0);
        let dot_nh = normal.dot(half_dir.clone()).clamp(0.0, 1.0);
        let dot_vh = view.clone().dot(half_dir.clone()).clamp(0.0, 1.0);

        let f = phong::f_schlick(self.f0, self.f90, dot_vh);
        let f = match self.iridescence_fresnel {
            Some(fresnel) => mix(f, fresnel, iridescence()),
            None => f,
        };
        let (v, d) = if self.anisotropic {
            let along_t = |v: &NodeRef| anisotropy_t().dot(v.clone());
            let along_b = |v: &NodeRef| anisotropy_b().dot(v.clone());
            let clamped_alpha_t = max(alpha_t(), alpha.clone());
            (
                v_ggx_smith_correlated_anisotropic(
                    clamped_alpha_t.clone(),
                    alpha.clone(),
                    along_t(&view),
                    along_b(&view),
                    along_t(&light),
                    along_b(&light),
                    dot_nv,
                    dot_nl,
                ),
                d_ggx_anisotropic(
                    clamped_alpha_t,
                    alpha,
                    dot_nh,
                    along_t(&half_dir),
                    along_b(&half_dir),
                ),
            )
        } else {
            (
                call(
                    &v_ggx_smith_correlated(),
                    vec![alpha.clone(), dot_nl, dot_nv],
                ),
                call(&d_ggx(), vec![alpha, dot_nh]),
            )
        };

        f.mul(v).mul(d)
    }
}

/// `D_Charlie( { roughness, dotNH } )` — Estevez and Kulla 2017, "Production
/// Friendly Microfacet Sheen BRDF", by way of Filament. A real WGSL `fn`,
/// because three.js gives it a layout.
fn d_charlie() -> Rc<FnDef> {
    thread_local! { static CELL: crate::nodes::node::Lazy<Rc<FnDef>> = const { crate::nodes::node::Lazy::new() }; }
    CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![("roughness", Type::F32), ("dotNH", Type::F32)],
                Type::F32,
                |args| {
                    let (roughness_value, dot_nh) = (args[0].clone(), args[1].clone());
                    let alpha = roughness_value.clone().mul(roughness_value);
                    let inv_alpha = float(1.0).div(alpha);
                    let cos2h = dot_nh.clone().mul(dot_nh);
                    // `2^( -14/2 )`, so `sin2h^2 > 0` in fp16.
                    let sin2h = max(cos2h.one_minus(), float(0.0078125));
                    float(2.0)
                        .add(inv_alpha.clone())
                        .mul(sin2h.pow(inv_alpha.mul(0.5)))
                        .div(2.0 * std::f64::consts::PI)
                },
            )
        })
    })
}

/// `V_Neubelt( { dotNV, dotNL } )` — Neubelt and Pettineo 2013, "Crafting a
/// Next-gen Material Pipeline for The Order: 1886".
fn v_neubelt() -> Rc<FnDef> {
    thread_local! { static CELL: crate::nodes::node::Lazy<Rc<FnDef>> = const { crate::nodes::node::Lazy::new() }; }
    CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![("dotNV", Type::F32), ("dotNL", Type::F32)],
                Type::F32,
                |args| {
                    let (dot_nv, dot_nl) = (args[0].clone(), args[1].clone());
                    float(1.0)
                        .div(
                            float(4.0)
                                .mul(dot_nl.clone().add(dot_nv.clone()).sub(dot_nl.mul(dot_nv))),
                        )
                        .saturate()
                },
            )
        })
    })
}

/// `BRDF_Sheen( { lightDirection } )` — `sheen * D_Charlie * V_Neubelt`.
///
/// No page on this ladder reaches it: `webgpu_loader_gltf_sheen` has no light
/// in the scene, so `PhysicalLightingModel.direct()` is never called and
/// neither `D_Charlie` nor `V_Neubelt` appears in three's own dump for it. It
/// is written from `BRDF_Sheen.js` all the same, because `direct()`'s sheen
/// branch is not optional in three and leaving it out would make the port's
/// lighting model quietly different for the first sheen page that does light
/// its model. `docs/nodes.md` §25.
pub fn brdf_sheen(light_direction: NodeRef) -> NodeRef {
    let half_dir = light_direction
        .clone()
        .add(position_view_direction())
        .normalize();

    let dot_nl = normal_view().dot(light_direction).saturate();
    let dot_nv = normal_view().dot(position_view_direction()).saturate();
    let dot_nh = normal_view().dot(half_dir).saturate();

    let d = call(&d_charlie(), vec![sheen_roughness(), dot_nh]);
    let v = call(&v_neubelt(), vec![dot_nv, dot_nl]);

    sheen().mul(d).mul(v)
}

/// `IBLSheenBRDF( { normal, viewDir, roughness } )` — the curve-fit of the
/// Charlie sheen BRDF integrated over the hemisphere, a real `fn`.
fn ibl_sheen_brdf(normal: NodeRef, view_dir: NodeRef, roughness_value: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![
                    ("normal", Type::Vec3),
                    ("viewDir", Type::Vec3),
                    ("roughness", Type::F32),
                ],
                Type::F32,
                |args| {
                    let roughness = args[2].clone();
                    let dot_nv = args[0].dot(args[1].clone()).saturate();
                    let r2 = roughness.mul(roughness.clone());
                    let r_inv = roughness.add(0.1).reciprocal();

                    let a = float(-1.9362)
                        .add(roughness.mul(1.0678))
                        .add(r2.mul(0.4573))
                        .sub(r_inv.mul(0.8469));
                    let b = float(-0.6014)
                        .add(roughness.mul(0.5538))
                        .sub(r2.mul(0.4670))
                        .sub(r_inv.mul(0.1255));

                    exp(a.mul(dot_nv).add(b)).saturate()
                },
            )
        })
    });
    call(&def, vec![normal, view_dir, roughness_value])
}

/// `IBLSheenBRDF( { normalView, positionViewDirection, sheenRoughness } )`,
/// the argument triple every indirect use passes.
fn sheen_albedo() -> NodeRef {
    ibl_sheen_brdf(normal_view(), position_view_direction(), sheen_roughness())
}

/// `sheen.r.max( sheen.g ).max( sheen.b ).mul( albedo ).oneMinus()` — the
/// energy the sheen lobe took, which the layer underneath does not get.
fn sheen_energy_comp(albedo: NodeRef) -> NodeRef {
    sheen()
        .x()
        .max(sheen().y())
        .max(sheen().z())
        .mul(albedo)
        .one_minus()
}

// ---------------------------------------------------------------------------
// BRDF_EON.js — Portsmouth et al. 2025, "EON: A Practical Energy-Preserving
// Rough Diffuse BRDF", https://jcgt.org/published/0014/01/06/
// ---------------------------------------------------------------------------

/// `EON_EPSILON`.
const EON_EPSILON: f64 = 1e-7;
/// `FON_A_COEFFICIENT` — `0.5 - 2 / ( 3 * Math.PI )`.
const FON_A_COEFFICIENT: f64 = 0.5 - 2.0 / (3.0 * std::f64::consts::PI);
/// `FON_AVERAGE_ALBEDO_COEFFICIENT` — `2 / 3 - 28 / ( 15 * Math.PI )`.
const FON_AVERAGE_ALBEDO_COEFFICIENT: f64 = 2.0 / 3.0 - 28.0 / (15.0 * std::f64::consts::PI);

/// `FON_DirectionalAlbedo( { mu, roughness, A } )` — a real `fn`.
fn fon_directional_albedo(mu: NodeRef, roughness_value: NodeRef, a: NodeRef) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![
                    ("mu", Type::F32),
                    ("roughness", Type::F32),
                    ("A", Type::F32),
                ],
                Type::F32,
                |args| {
                    let mu_comp = args[0].one_minus();
                    let g_over_pi = mu_comp.mul(
                        mu_comp
                            .mul(
                                mu_comp
                                    .mul(mu_comp.mul(0.0714429953).sub(0.332181442))
                                    .add(0.491881867),
                            )
                            .add(0.0571085289),
                    );
                    args[2].mul(args[1].mul(g_over_pi).add(1.0))
                },
            )
        })
    });
    call(&def, vec![mu, roughness_value, a])
}

/// `A = roughness.mul( FON_A_COEFFICIENT ).add( 1.0 ).reciprocal()`.
fn fon_a(roughness_value: NodeRef) -> NodeRef {
    roughness_value.mul(FON_A_COEFFICIENT).add(1.0).reciprocal()
}

/// `averageAlbedo` and `rhoMultiScatter`, which `BRDF_EON` and
/// `EON_DirectionalAlbedo` build the same way.
fn eon_multi_scatter(rho: NodeRef, roughness_value: NodeRef, a: NodeRef) -> (NodeRef, NodeRef) {
    let average_albedo = a.mul(roughness_value.mul(FON_AVERAGE_ALBEDO_COEFFICIENT).add(1.0));
    let rho_multi_scatter = rho
        .clone()
        .mul(rho.clone())
        .mul(average_albedo.clone())
        .div(
            rho.mul(average_albedo.clone().one_minus())
                .one_minus()
                .max(EON_EPSILON),
        );
    (average_albedo, rho_multi_scatter)
}

/// `EON_DirectionalAlbedo( { diffuseColor, roughness, dotNV } )` — the
/// albedo of the EON lobe seen from `dotNV`, which the indirect diffuse terms
/// use in place of `DiffuseContribution` when `useDiffuseRoughness` is on. A
/// `Fn()` with a layout, so it is a WGSL function. The `select` becomes an `if` / `else` into a var, as three's
/// `ConditionalNode` does.
pub fn eon_directional_albedo(
    diffuse_color_value: NodeRef,
    roughness_value: NodeRef,
    dot_nv: NodeRef,
) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![
                    ("diffuseColor", Type::Vec3),
                    ("roughness", Type::F32),
                    ("dotNV", Type::F32),
                ],
                Type::Vec3,
                |args| {
                    let (roughness, dot_nv) = (args[1].clone(), args[2].clone());
                    let rho = args[0].clamp(0.0, 1.0);
                    let a = fon_a(roughness.clone());
                    let directional_albedo = fon_directional_albedo(
                        dot_nv.clamp(0.0, 1.0),
                        roughness.clone(),
                        a.clone(),
                    );
                    let (_, rho_multi_scatter) =
                        eon_multi_scatter(rho.clone(), roughness.clone(), a);
                    let eon_albedo = rho
                        .mul(directional_albedo.clone())
                        .add(rho_multi_scatter.mul(directional_albedo.one_minus()));

                    roughness
                        .less_than_equal(EON_EPSILON)
                        .select(rho, eon_albedo)
                },
            )
        })
    });
    call(&def, vec![diffuse_color_value, roughness_value, dot_nv])
}

/// `BRDF_EON( { lightDirection, diffuseColor, roughness } )` with the default
/// `normalView` / `positionViewDirection`. No graded page reaches it — the
/// one diffuse-roughness page is lit by its environment alone — but
/// `direct()` is ported with it so a first lit page does not find a
/// Lambert lobe where three has this one.
pub fn brdf_eon(
    light_direction: NodeRef,
    diffuse_color_value: NodeRef,
    roughness_value: NodeRef,
) -> NodeRef {
    let rho = diffuse_color_value.clamp(0.0, 1.0);
    let dot_nl = normal_view().dot(light_direction.clone()).clamp(0.0, 1.0);
    let dot_nv = normal_view().dot(position_view_direction()).clamp(0.0, 1.0);
    let s = light_direction
        .dot(position_view_direction())
        .sub(dot_nl.clone().mul(dot_nv.clone()));
    let s_over_t = s.greater_than(0.0).select(
        s.clone()
            .div(dot_nl.clone().max(dot_nv.clone()).max(EON_EPSILON)),
        s,
    );

    let a = fon_a(roughness_value.clone());
    let single_scatter = rho
        .clone()
        .mul(RECIPROCAL_PI)
        .mul(a.clone())
        .mul(roughness_value.clone().mul(s_over_t).add(1.0));

    let albedo_v = fon_directional_albedo(dot_nv, roughness_value.clone(), a.clone());
    let albedo_l = fon_directional_albedo(dot_nl, roughness_value.clone(), a.clone());
    let (average_albedo, rho_multi_scatter) =
        eon_multi_scatter(rho.clone(), roughness_value.clone(), a);
    let multi_scatter = rho_multi_scatter
        .mul(RECIPROCAL_PI)
        .mul(albedo_v.one_minus().max(EON_EPSILON))
        .mul(albedo_l.one_minus().max(EON_EPSILON))
        .div(average_albedo.one_minus().max(EON_EPSILON));
    let eon = single_scatter.add(multi_scatter);

    roughness_value
        .less_than_equal(EON_EPSILON)
        .select(rho.mul(RECIPROCAL_PI), eon)
}

/// `DFGLUT( { roughness, dotNV } )` — the 16×16 RG16F table, sampled with an
/// explicit UV so no texture matrix is applied, and at mip level 0
/// (`dfgLUT.sample( uv ).level( 0 )`).
fn dfg_sample(roughness_value: NodeRef, dot_nv: NodeRef) -> NodeRef {
    let lut = dfg_lut();
    texture_level(
        &lut,
        join(Type::Vec2, vec![roughness_value, dot_nv]),
        float(0.0),
    )
    .xy()
}

/// `EnvironmentBRDF_MultiScattering( { specularColor, specularF90, dfg } )` —
/// the single- plus multiple-scattering albedo of the specular lobe,
/// Fdez-Agüera's approximation. A real WGSL `fn`, because three gives it a
/// layout; it takes the DFG sample, so its three uses share one tap.
fn environment_brdf_multi_scattering() -> Rc<FnDef> {
    thread_local! { static CELL: crate::nodes::node::Lazy<Rc<FnDef>> = const { crate::nodes::node::Lazy::new() }; }
    CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![
                    ("specularColor", Type::Vec3),
                    ("specularF90", Type::F32),
                    ("dfg", Type::Vec2),
                ],
                Type::Vec3,
                |args| {
                    let (specular_color_value, f90, dfg) =
                        (args[0].clone(), args[1].clone(), args[2].clone());

                    let fss_ess = specular_color_value
                        .clone()
                        .mul(dfg.x())
                        .add(f90.mul(dfg.y()));

                    let ess = dfg.x().add(dfg.y());
                    let ems = ess.one_minus();

                    // `Favg = specularColor + ( 1 - specularColor ) * 1/21`.
                    let favg = specular_color_value
                        .clone()
                        .add(specular_color_value.one_minus().mul(0.047619));
                    let fms = fss_ess
                        .clone()
                        .mul(favg.clone())
                        .div(ems.clone().mul(favg).one_minus());

                    fss_ess.add(fms.mul(ems))
                },
            )
        })
    })
}

/// `applyIndirectCoverage( value, source )` — the RGB of an indirect source
/// added to the value, scaled down by the coverage in the source's alpha.
pub(super) fn apply_indirect_coverage(value: NodeRef, source: Option<&NodeRef>) -> NodeRef {
    match source {
        Some(source) => value.mul(source.a().one_minus()).add(source.rgb()),
        None => value,
    }
}

/// `multiBounceOcclusion( visibility, albedo )` — Jimenez et al. 2016,
/// "Practical Realtime Strategies for Accurate Indirect Occlusion": the
/// light that leaves an occluded point after bouncing between surfaces of
/// that albedo. Never darker than `visibility`, and coloured by the albedo.
fn multi_bounce_occlusion(visibility: NodeRef, albedo: NodeRef) -> NodeRef {
    let a = albedo.clone().mul(2.0404).sub(0.3324);
    let b = albedo.clone().mul(-4.7951).add(0.6417);
    let c = albedo.mul(2.7552).add(0.6903);

    visibility
        .clone()
        .mul(a)
        .add(b)
        .mul(visibility.clone())
        .add(c)
        .mul(visibility.clone())
        .max(visibility)
}

// ---------------------------------------------------------------------------
// PhysicalLightingModel
// ---------------------------------------------------------------------------

/// `new PhysicalLightingModel( clearcoat, sheen, iridescence, anisotropy,
/// transmission, dispersion, retroreflection, diffuseRoughness )`.
/// Dispersion only matters to [`Physical::start`]; iridescence is
/// `MeshPhysicalNodeMaterial.useIridescence`,
/// which `webgpu_loader_gltf_iridescence`'s lamp turns on;
/// `sheen` is `MeshPhysicalNodeMaterial.useSheen`, which
/// `webgpu_loader_gltf_sheen`'s fabric turns on, and clearcoat and anisotropy
/// are the two the barn lamp turns on.
pub struct Physical {
    /// `this.dfg` — `toConst( 'dfg' )`.
    pub dfg: NodeRef,
    /// `this.multiScatteringCompensation`.
    pub multi_scattering_compensation: NodeRef,
    /// `this.totalScatteringDielectric` — the dielectric single- plus
    /// multiple-scattering term, which both indirect terms read.
    pub total_scattering_dielectric: NodeRef,
    /// `this.eonDirectionalAlbedo` — `EON_DirectionalAlbedo` at the view
    /// angle, `None` without `diffuse_roughness`.
    pub eon_directional_albedo: Option<NodeRef>,
    /// `this.sheen`. Every sheen branch below is gated on it, and with it
    /// false the emitted WGSL is what it was before sheen existed.
    pub sheen: bool,
    /// `this.clearcoat` — the flag that gives the model its three clearcoat
    /// accumulators and the extra lobe in `indirectSpecular()` / `finish()`.
    pub clearcoat: bool,
    /// `this.anisotropy` — `direct()` stretches its specular lobe, and
    /// `indirect_radiance()` reflects about `bentNormalView` rather than
    /// `normalView`.
    pub anisotropy: bool,
    /// `this.diffuseRoughness` — `useDiffuseRoughness`: the two diffuse
    /// terms take the EON lobe instead of Lambert's.
    pub diffuse_roughness: bool,
    /// `this.retroreflection` — `direct()` blends the specular lobe with one
    /// seen from the reflected view direction, by `Retroreflectivity`.
    pub retroreflection: bool,
    /// `this.iridescenceFresnel` — `mix( dielectric, metallic, metalness )`
    /// of the two `evalIridescence` results, read only by `direct()`; `None`
    /// when the material is not iridescent.
    pub iridescence_fresnel: Option<NodeRef>,
    /// `this.iridescenceF0Dielectric` — the F0 `computeMultiscattering`
    /// blends the dielectric path towards by `Iridescence`.
    pub iridescence_f0_dielectric: Option<NodeRef>,
    /// `this.iridescenceF0Metallic` — the same for the metallic path.
    pub iridescence_f0_metallic: Option<NodeRef>,
    /// `builder.context.backdrop` — `getIBLVolumeRefraction()`'s `vec4`, set
    /// by the transmission branch of `start()` and read once more where
    /// `LightsNode` blends it into `totalDiffuse`.
    pub backdrop: Option<NodeRef>,
    /// `SSSLightingModel.useSSS`, with the nodes it reads; `None` is a plain
    /// `PhysicalLightingModel`.
    pub sss: Option<Sss>,
}

/// `MeshSSSNodeMaterial.js`' `SSSLightingModel`: what `direct()` adds before
/// the physical model's own terms.
pub struct Sss {
    color: NodeRef,
    distortion: NodeRef,
    ambient: NodeRef,
    attenuation: NodeRef,
    power: NodeRef,
    scale: NodeRef,
}

impl Sss {
    /// `useSSS`: a Physical material with a `thicknessColorNode`. The other
    /// five default to the material's own constants.
    pub(crate) fn of(material: &MeshBasicNodeMaterial) -> Option<Self> {
        if material.kind != MaterialKind::Physical {
            return None;
        }
        let or = |node: &Option<NodeRef>, default| node.clone().unwrap_or_else(|| float(default));
        Some(Self {
            color: material.thickness_color_node.clone()?,
            distortion: or(&material.thickness_distortion_node, 0.1),
            ambient: or(&material.thickness_ambient_node, 0.0),
            attenuation: or(&material.thickness_attenuation_node, 0.1),
            power: or(&material.thickness_power_node, 2.0),
            scale: or(&material.thickness_scale_node, 10.0),
        })
    }

    /// `SSSLightingModel.direct()`, short of its `super.direct()`.
    fn direct(
        &self,
        light_direction: NodeRef,
        light_color: NodeRef,
        direct_diffuse: &NodeRef,
        out: &mut Vec<NodeRef>,
    ) {
        let scattering_half = light_direction
            .add(normal_view().mul(self.distortion.clone()))
            .normalize();
        let scattering_dot = position_view_direction()
            .dot(scattering_half.negate())
            .clamp(0.0, 1.0)
            .pow(self.power.clone())
            .mul(self.scale.clone());
        // `vec3( … )`: the thickness colour may be a texture's `vec4`.
        let scattering_illu = scattering_dot
            .add(self.ambient.clone())
            .mul(self.color.clone())
            .xyz();
        out.push(direct_diffuse.assign(
            direct_diffuse.add(scattering_illu.mul(self.attenuation.clone().mul(light_color))),
        ));
    }
}

impl Physical {
    /// `PhysicalLightingModel.start()`: with clearcoat or sheen the lobes'
    /// accumulators, with iridescence the thin-film Fresnel and F0s, with
    /// transmission the screen-space backdrop, then the DFG lookup, the
    /// direct-light multi-scattering compensation, the dielectric scattering
    /// and, with a diffuse roughness, the EON albedo. The DFG lookup and the
    /// compensation are `toConst`, so they materialise where they are first
    /// used; the accumulators and `totalScatteringDielectric` are `toVar` and
    /// so land here.
    #[allow(clippy::too_many_arguments)] // one flag per `PhysicalLightingModel` argument
    pub fn start(
        sheen: bool,
        clearcoat: bool,
        diffuse_roughness: bool,
        iridescence: bool,
        anisotropy: bool,
        retroreflection: bool,
        dispersion: bool,
        opaque_frame: Option<&transmission::OpaqueFrame>,
        out: &mut Vec<NodeRef>,
    ) -> Self {
        // The three clearcoat accumulators are vars with a zero initialiser:
        // the var as a statement emits it, once (issue #281).
        if clearcoat {
            out.push(clearcoat_radiance());
            out.push(clearcoat_specular_direct());
            out.push(clearcoat_specular_indirect());
        }

        if sheen {
            out.push(sheen_specular_direct().assign(vec3(0.0, 0.0, 0.0)));
            out.push(sheen_specular_indirect().assign(vec3(0.0, 0.0, 0.0)));
        }

        let (iridescence_fresnel, iridescence_f0_dielectric, iridescence_f0_metallic) =
            if iridescence {
                let (fresnel, f0_dielectric, f0_metallic) = iridescence_terms();
                (Some(fresnel), Some(f0_dielectric), Some(f0_metallic))
            } else {
                (None, None, None)
            };

        // The transmission branch runs before the DFG lookup, and its
        // `diffuseColor.a.mulAssign()` is what pulls the whole screen-space
        // read into the flow here rather than at `totalDiffuse`.
        let backdrop = opaque_frame.map(|frame| {
            let v = transmission::world_view_vector();
            // Three keeps the refraction result in a var (`nodeVar42`), which
            // both the `DiffuseColor.w` write below and `total_diffuse()` read;
            // without the var the whole bicubic expression is emitted twice.
            let backdrop = to_var(
                None,
                transmission::ibl_volume_refraction(
                    &frame.texture,
                    normal_world(),
                    v,
                    position_world(),
                    dispersion,
                    Self::environment_brdf,
                ),
            );
            out.push(diffuse_color().w().assign(diffuse_color().w().mul(mix(
                float(1.0),
                backdrop.clone().w(),
                transmission(),
            ))));
            backdrop
        });

        let dot_nv = normal_view().dot(position_view_direction()).clamp(0.0, 1.0);
        let dfg = dfg_sample(roughness(), dot_nv.clone());

        // `Ess` — the energy of the single-scattering lobe in a white furnace.
        let ess = dfg.x().add(dfg.y());
        let multi_scattering_compensation = to_const(
            Some("multiScatteringCompensation"),
            specular_color_blended()
                .mul(ess.reciprocal().sub(1.0))
                .add(1.0),
        );
        out.push(multi_scattering_compensation.clone());

        let total_scattering_dielectric = to_var(
            Some("totalScatteringDielectric"),
            compute_multiscattering(&dfg, specular_color(), iridescence_f0_dielectric.as_ref()),
        );
        out.push(total_scattering_dielectric.clone());

        let eon_directional_albedo = diffuse_roughness.then(|| {
            eon_directional_albedo(
                diffuse_color().rgb(),
                crate::nodes::tsl::diffuse_roughness(),
                dot_nv,
            )
        });

        Self {
            dfg,
            multi_scattering_compensation,
            total_scattering_dielectric,
            eon_directional_albedo,
            sheen,
            clearcoat,
            anisotropy,
            diffuse_roughness,
            retroreflection,
            iridescence_fresnel,
            iridescence_f0_dielectric,
            iridescence_f0_metallic,
            backdrop,
            sss: None,
        }
    }

    /// `LightsNode.setup()`'s backdrop blend: with a backdrop the diffuse total
    /// is `mix( vec4( totalDiffuse, 1 ), backdrop, backdropAlpha ).xyz`, where
    /// the alpha is `Transmission`.
    pub fn total_diffuse(&self, direct_plus_indirect: NodeRef) -> NodeRef {
        match &self.backdrop {
            Some(backdrop) => mix(
                vec4_join(vec![direct_plus_indirect, float(1.0)]),
                backdrop.clone(),
                transmission(),
            )
            .xyz(),
            None => direct_plus_indirect,
        }
    }

    /// `PhysicalLightingModel.finish()` — after `setupLighting()` has summed
    /// the four accumulators, the clearcoat branch attenuates that base lobe
    /// by the coat's Fresnel and adds the coat's own specular on top, and the
    /// sheen lobe is then added, unattenuated.
    pub fn finish(&self, out: &mut Vec<NodeRef>) {
        if self.clearcoat {
            let dot_nvcc = clearcoat_normal_view()
                .dot(position_view_direction())
                .clamp(0.0, 1.0);
            let fcc = phong::f_schlick(vec3(0.04, 0.04, 0.04), float(1.0), dot_nvcc);
            let value = outgoing_light().mul(clearcoat().mul(fcc).one_minus()).add(
                clearcoat_specular_direct()
                    .add(clearcoat_specular_indirect())
                    .mul(clearcoat()),
            );
            out.push(outgoing_light().assign(value));
        }

        if self.sheen {
            out.push(
                outgoing_light().assign(
                    outgoing_light()
                        .add(sheen_specular_direct())
                        .add(sheen_specular_indirect()),
                ),
            );
        }
    }

    /// `EnvironmentBRDF( { dotNV, specularColor, specularF90, roughness } )` —
    /// the split-sum approximation over the DFG table.
    pub(crate) fn environment_brdf(
        dot_nv: NodeRef,
        specular_color_value: NodeRef,
        specular_f90_value: NodeRef,
        roughness_value: NodeRef,
    ) -> NodeRef {
        let fab = dfg_sample(roughness_value, dot_nv);
        specular_color_value
            .mul(fab.x())
            .add(specular_f90_value.mul(fab.y()))
    }

    /// `PhysicalLightingModel.directRectArea()`: the rectangle's integral
    /// over the specular lobe, taken by transforming its corners with the
    /// inverse LTC matrix the tables give for this roughness and view angle,
    /// and over the diffuse one, whose matrix is the identity.
    pub fn direct_rect_area(&self, data: &phong::RectAreaLightData, out: &mut Vec<NodeRef>) {
        let phong::RectAreaLightData {
            light_color,
            light_position,
            half_width,
            half_height,
            ltc_1,
            ltc_2,
        } = data;

        // counterclockwise; light shines in local neg z direction
        let p0 = light_position
            .add(half_width.clone())
            .sub(half_height.clone());
        let p1 = light_position
            .sub(half_width.clone())
            .sub(half_height.clone());
        let p2 = light_position
            .sub(half_width.clone())
            .add(half_height.clone());
        let p3 = light_position
            .add(half_width.clone())
            .add(half_height.clone());

        let evaluate = |n: NodeRef, p: NodeRef, m_inv: NodeRef| {
            ltc_evaluate(
                n,
                position_view_direction(),
                p,
                m_inv,
                p0.clone(),
                p1.clone(),
                p2.clone(),
                p3.clone(),
            )
        };
        let inverse_matrix = |t1: &NodeRef| {
            mat3_join(vec![
                vec3_join(vec![t1.x(), float(0.0), t1.y()]),
                vec3(0.0, 1.0, 0.0),
                vec3_join(vec![t1.z(), float(0.0), t1.w()]),
            ])
        };
        // LTC Fresnel approximation by Stephen Hill:
        // http://blog.selfshadow.com/publications/s2016-advances/s2016_ltc_fresnel.pdf
        let fresnel = |f0: NodeRef, f90: NodeRef, t2: &NodeRef| {
            f0.mul(t2.x()).add(f90.sub(f0.clone()).mul(t2.y()))
        };

        let p = to_var(None, position_view());
        let uv = ltc_uv(normal_view(), position_view_direction(), roughness());
        let t1 = to_var(None, texture_level(ltc_1, uv.clone(), float(0.0)));
        let t2 = to_var(None, texture_level(ltc_2, uv, float(0.0)));
        let m_inv = to_var(None, inverse_matrix(&t1));
        let specular_fresnel = to_var(None, fresnel(specular_color_blended(), specular_f90(), &t2));

        // `toVar()` puts each at the head of the stack, in this order,
        // whatever reads it first.
        out.extend([p.clone(), t1, t2, m_inv.clone(), specular_fresnel.clone()]);

        out.push(
            direct_specular().add_assign(light_color.mul(specular_fresnel).mul(evaluate(
                normal_view(),
                p.clone(),
                m_inv,
            ))),
        );

        let identity = mat3_join(vec![
            float(1.0),
            float(0.0),
            float(0.0),
            float(0.0),
            float(1.0),
            float(0.0),
            float(0.0),
            float(0.0),
            float(1.0),
        ]);
        out.push(direct_diffuse().add_assign(
            light_color.mul(diffuse_contribution()).mul(evaluate(
                normal_view(),
                p.clone(),
                identity,
            )),
        ));

        if self.clearcoat {
            let ncc = clearcoat_normal_view();
            let uv = ltc_uv(
                ncc.clone(),
                position_view_direction(),
                clearcoat_roughness(),
            );
            let t1 = texture_level(ltc_1, uv.clone(), float(0.0));
            let t2 = texture_level(ltc_2, uv, float(0.0));
            // `clearcoatF0` is `vec3( 0.04 )` and `clearcoatF90` `float( 1 )`.
            let fresnel = fresnel(vec3(0.04, 0.04, 0.04), float(1.0), &t2);
            out.push(
                clearcoat_specular_direct().add_assign(light_color.mul(fresnel).mul(evaluate(
                    ncc,
                    p,
                    inverse_matrix(&t1),
                ))),
            );
        }
    }

    /// `PhysicalLightingModel.direct( { lightDirection, lightColor } )`.
    pub fn direct(&self, light_direction: NodeRef, light_color: NodeRef, out: &mut Vec<NodeRef>) {
        self.direct_to(light_direction, light_color, &DirectTarget::default(), out);
    }

    /// [`direct`](Self::direct) with a `reflectedLight` of the caller's.
    pub(crate) fn direct_to(
        &self,
        light_direction: NodeRef,
        light_color: NodeRef,
        reflected_light: &DirectTarget,
        out: &mut Vec<NodeRef>,
    ) {
        let DirectTarget {
            diffuse: direct_diffuse,
            specular: direct_specular,
        } = reflected_light;
        if let Some(sss) = &self.sss {
            sss.direct(
                light_direction.clone(),
                light_color.clone(),
                direct_diffuse,
                out,
            );
        }

        let dot_nl = normal_view().dot(light_direction.clone()).clamp(0.0, 1.0);
        // `irradiance` is `.toVar()` in three; without sheen nothing assigns
        // to it again, so the port leaves it inline there and every already
        // green example generates exactly the WGSL it did before.
        // (Clearcoat does not assign to it either, but three's clearcoat pages
        // are the only ones that show the var, so it follows them there.)
        let irradiance = if self.sheen || self.clearcoat || self.retroreflection {
            to_var(None, dot_nl.mul(light_color.clone()))
        } else {
            dot_nl.mul(light_color.clone())
        };

        if self.sheen {
            out.push(
                sheen_specular_direct().assign(
                    sheen_specular_direct()
                        .add(irradiance.clone().mul(brdf_sheen(light_direction.clone()))),
                ),
            );

            // The view and the light each see their own sheen albedo here;
            // the energy taken is the larger of the two.
            let albedo_v = sheen_albedo();
            let albedo_l =
                ibl_sheen_brdf(normal_view(), light_direction.clone(), sheen_roughness());

            out.push(
                irradiance.clone().assign(
                    irradiance
                        .clone()
                        .mul(sheen_energy_comp(albedo_v.max(albedo_l))),
                ),
            );
        }

        if self.clearcoat {
            // `clearcoatF0` is `vec3( 0.04 )` and `clearcoatF90` `float( 1 )`.
            let dot_nlcc = clearcoat_normal_view()
                .dot(light_direction.clone())
                .clamp(0.0, 1.0);
            let cc_irradiance = dot_nlcc.mul(light_color);
            out.push(
                clearcoat_specular_direct().assign(
                    clearcoat_specular_direct().add(
                        cc_irradiance.mul(
                            Ggx {
                                roughness: clearcoat_roughness(),
                                normal: clearcoat_normal_view(),
                                ..Ggx::new(
                                    light_direction.clone(),
                                    vec3(0.04, 0.04, 0.04),
                                    float(1.0),
                                )
                            }
                            .build(),
                        ),
                    ),
                ),
            );
        }

        // glTF's `fresnel_mix`: light reflected by the specular interface is not
        // available to the diffuse layer.
        let half_dir = light_direction
            .clone()
            .add(position_view_direction())
            .normalize();
        let dot_vh = position_view_direction().dot(half_dir).clamp(0.0, 1.0);
        let f = phong::f_schlick(specular_color(), specular_f90(), dot_vh);

        let diffuse_brdf = if self.diffuse_roughness {
            brdf_eon(
                light_direction.clone(),
                diffuse_color().rgb(),
                diffuse_roughness(),
            )
            .mul(metalness().one_minus())
        } else {
            brdf_lambert(diffuse_contribution())
        };

        let specular_lobe = || Ggx {
            iridescence_fresnel: self.iridescence_fresnel.clone(),
            anisotropic: self.anisotropy,
            ..Ggx::new(
                light_direction.clone(),
                specular_color_blended(),
                specular_f90(),
            )
        };
        let specular_brdf = specular_lobe().build();

        // The lobe as the mirrored viewer would see it: its half vector meets
        // the normal when the light sits at the eye.
        let (f, specular_brdf) = if self.retroreflection {
            let retro_view_direction = reflect(position_view_direction().negate(), normal_view());
            let retro_half_dir = light_direction
                .clone()
                .add(retro_view_direction.clone())
                .normalize();
            let dot_retro_vh = retro_view_direction
                .clone()
                .dot(retro_half_dir)
                .clamp(0.0, 1.0);
            let retro_f = phong::f_schlick(specular_color(), specular_f90(), dot_retro_vh);
            let retro_specular_brdf = Ggx {
                view_direction: retro_view_direction,
                ..specular_lobe()
            }
            .build();
            (
                mix(f, retro_f, retroreflectivity().saturate()),
                mix(
                    specular_brdf,
                    retro_specular_brdf,
                    retroreflectivity().saturate(),
                ),
            )
        } else {
            (f, specular_brdf)
        };

        out.push(
            direct_diffuse.assign(
                direct_diffuse.add(irradiance.clone().mul(diffuse_brdf).mul(f.one_minus())),
            ),
        );
        out.push(
            direct_specular.assign(
                direct_specular.add(
                    irradiance
                        .mul(specular_brdf)
                        .mul(self.multi_scattering_compensation.clone()),
                ),
            ),
        );
    }

    /// `PhysicalLightingModel.indirectRadiance( radianceAt )` — an ambient or
    /// hemisphere light reflected as a distant environment: `radiance_at` is
    /// the light's prefiltered radiance along a world direction at a
    /// roughness, looked up where `EnvironmentNode` looks its PMREM up.
    pub fn indirect_radiance(
        &self,
        radiance_at: &dyn Fn(NodeRef, NodeRef) -> NodeRef,
        out: &mut Vec<NodeRef>,
    ) {
        let radiance_along = |normal: NodeRef, roughness_value: NodeRef| {
            radiance_at(
                reflect_vector_of_roughness(normal, roughness_value.clone()),
                roughness_value,
            )
        };

        let normal = if self.anisotropy {
            bent_normal_view()
        } else {
            normal_view()
        };
        let value = radiance_along(normal.clone(), roughness());
        let value = if self.retroreflection {
            let retro = radiance_at(retro_vector_of_roughness(normal, roughness()), roughness());
            mix(value, retro, retroreflectivity().saturate())
        } else {
            value
        };
        out.push(radiance().assign(radiance().add(value)));

        if self.clearcoat {
            out.push(
                clearcoat_radiance().assign(clearcoat_radiance().add(radiance_along(
                    clearcoat_normal_view(),
                    clearcoat_roughness(),
                ))),
            );
        }
    }

    /// `PhysicalLightingModel.indirectDiffuse()` — all the irradiance, the
    /// environment's included, occluded, less the energy the specular lobe
    /// took. The occlusion is applied here, before the BRDF, and multiplied
    /// back up for the light bounced between surfaces of this albedo; the
    /// sheen lobe takes it plain.
    ///
    /// `source` is `getIndirectDiffuseNode( builder )`: irradiance and
    /// coverage, laid over the occluded irradiance of both lobes and not
    /// occluded itself.
    pub fn indirect_diffuse(&self, source: Option<&NodeRef>, out: &mut Vec<NodeRef>) {
        let diffuse_brdf = match &self.eon_directional_albedo {
            Some(albedo) => albedo
                .clone()
                .mul(metalness().one_minus())
                .mul(RECIPROCAL_PI),
            None => brdf_lambert(diffuse_contribution()),
        };

        let diffuse_irradiance = apply_indirect_coverage(
            irradiance().mul(multi_bounce_occlusion(
                ambient_occlusion(),
                diffuse_contribution(),
            )),
            source,
        );
        let diffuse = to_var(
            None,
            diffuse_irradiance
                .mul(diffuse_brdf)
                .mul(self.total_scattering_dielectric.one_minus()),
        );
        out.push(diffuse.clone());

        if self.sheen {
            // Not a `toVar` in three: the node is simply read twice, and the
            // builder gives a shared node a temp of its own.
            let albedo = sheen_albedo();
            out.push(
                sheen_specular_indirect().assign(
                    sheen_specular_indirect().add(
                        apply_indirect_coverage(irradiance().mul(ambient_occlusion()), source)
                            .mul(sheen())
                            .mul(albedo.clone())
                            .mul(RECIPROCAL_PI),
                    ),
                ),
            );

            out.push(
                diffuse
                    .clone()
                    .assign(diffuse.clone().mul(sheen_energy_comp(albedo))),
            );
        }

        out.push(indirect_diffuse().assign(indirect_diffuse().add(diffuse)));
    }

    /// `PhysicalLightingModel.indirectSpecular()`: dielectric and metallic
    /// scattering computed separately and mixed by metalness, both scaling
    /// `radiance`. The multiple-scattering lobe has the shape of the single
    /// one (Turquin), so nothing here reads the irradiance.
    ///
    /// `environment_specular` false is `webgpu_postprocessing_ssr_denoise`'s
    /// patch of this method (`MeshBasicNodeMaterial::environment_specular`):
    /// `builder.context.radiance = vec3( 0 )`, so the specular term reads a
    /// zero vector rather than the `radiance` var, and on a clearcoat model
    /// `clearcoatRadiance.assign( vec3( 0 ) )` ahead of the clearcoat term.
    ///
    /// `source` is `builder.context.getIndirectSpecular`'s node — radiance
    /// premultiplied by coverage — which `applyIndirectCoverage()` lays over
    /// `radiance` before the scattering. The clearcoat lobe keeps the
    /// environment's own.
    pub fn indirect_specular(
        &self,
        environment_specular: bool,
        source: Option<&NodeRef>,
        out: &mut Vec<NodeRef>,
    ) {
        if self.clearcoat {
            if !environment_specular {
                out.push(clearcoat_radiance().assign(vec3(0.0, 0.0, 0.0)));
            }

            let dot_nvcc = clearcoat_normal_view()
                .dot(position_view_direction())
                .clamp(0.0, 1.0);
            let clearcoat_env = Self::environment_brdf(
                dot_nvcc,
                vec3(0.04, 0.04, 0.04),
                float(1.0),
                clearcoat_roughness(),
            );
            out.push(clearcoat_specular_indirect().assign(
                clearcoat_specular_indirect().add(clearcoat_radiance().mul(clearcoat_env)),
            ));
        }

        let total_scattering_metallic = compute_multiscattering(
            &self.dfg,
            diffuse_color().rgb(),
            self.iridescence_f0_metallic.as_ref(),
        );
        let total_scattering = mix(
            self.total_scattering_dielectric.clone(),
            total_scattering_metallic,
            metalness(),
        );

        let radiance = if environment_specular {
            radiance()
        } else {
            vec3(0.0, 0.0, 0.0)
        };
        // The source is a `toVar()` written at its first read.
        let source = source.map(|source| to_var(None, source.clone()));
        let radiance = apply_indirect_coverage(radiance, source.as_ref());
        let specular = to_var(None, radiance.mul(total_scattering));
        out.push(specular.clone());

        if self.sheen {
            out.push(
                specular
                    .clone()
                    .assign(specular.clone().mul(sheen_energy_comp(sheen_albedo()))),
            );
        }

        out.push(indirect_specular().assign(indirect_specular().add(specular)));
    }

    /// `PhysicalLightingModel.ambientOcclusion()` — the specular lobes only:
    /// the coat's by its own normal and roughness, the base's multiplied back
    /// up for the light bounced between surfaces of its F0.
    pub fn ambient_occlusion(&self, out: &mut Vec<NodeRef>) {
        // `computeSpecularOcclusion( normal, roughness )`.
        let specular_occlusion = |normal: NodeRef, roughness_value: NodeRef| {
            let dot_nv = normal.dot(position_view_direction()).clamp(0.0, 1.0);
            let ao_nv = dot_nv.add(ambient_occlusion());
            let ao_exp = roughness_value.mul(-16.0).one_minus().negate().exp2();
            ambient_occlusion()
                .sub(ao_nv.pow(ao_exp).one_minus())
                .clamp(0.0, 1.0)
        };

        if self.clearcoat {
            out.push(
                clearcoat_specular_indirect().assign(clearcoat_specular_indirect().mul(
                    specular_occlusion(clearcoat_normal_view(), clearcoat_roughness()),
                )),
            );
        }

        let occlusion = specular_occlusion(normal_view(), roughness());
        out.push(indirect_specular().assign(
            indirect_specular().mul(multi_bounce_occlusion(occlusion, specular_color_blended())),
        ));
    }
}

/// `computeMultiscattering( specularF90, f0, iridescenceF0 )` —
/// `EnvironmentBRDF_MultiScattering` at the shared DFG sample, the F0 blended
/// towards the thin film's by `Iridescence` when the material has one. The
/// `mix` is built anew by each call.
fn compute_multiscattering(
    dfg: &NodeRef,
    f0: NodeRef,
    iridescence_f0: Option<&NodeRef>,
) -> NodeRef {
    let specular_color_value = match iridescence_f0 {
        Some(iridescence_f0) => mix(f0, iridescence_f0.clone(), iridescence()),
        None => f0,
    };
    call(
        &environment_brdf_multi_scattering(),
        vec![specular_color_value, specular_f90(), dfg.clone()],
    )
}

/// `BRDF_Lambert( { diffuseColor } )`.
pub fn brdf_lambert(diffuse: NodeRef) -> NodeRef {
    diffuse.mul(RECIPROCAL_PI)
}

/// One light of `LightsNode`'s list through `PhysicalLightingModel`: the
/// ambient and hemisphere lights add to `irradiance` and are reflected through
/// `indirectRadiance()`, the analytic ones go through `direct()` with
/// `LightNode.setup()`'s direction/colour pair, and a `RectAreaLight` through
/// `directRectArea()`.
pub(crate) fn direct_light(
    model: &Physical,
    light: &LightDesc,
    ltc: Option<&LtcPair>,
    received_shadow_position: Option<&NodeRef>,
    out: &mut Vec<NodeRef>,
) {
    if let Some(data) = phong::setup_rect_area_light(light, ltc) {
        model.direct_rect_area(&data, out);
        return;
    }
    if let Some((light_direction, light_color)) =
        phong::setup_light(light, received_shadow_position, out)
    {
        model.direct(light_direction, light_color, out);
    } else if let Some(radiance_at) = phong::radiance_at(light) {
        model.indirect_radiance(&radiance_at, out);
    }
}

// ---------------------------------------------------------------------------
// iridescence — `PhysicalLightingModel.js`' thin-film block
// ---------------------------------------------------------------------------

/// The iridescence branch of `PhysicalLightingModel.start()`: two
/// `evalIridescence` calls (over `specularColor` and `diffuseColor.rgb`) at
/// `dotNVi`, returned as `( iridescenceFresnel, iridescenceF0Dielectric,
/// iridescenceF0Metallic )`. Nothing here is a `toVar`, so none of it is
/// emitted until something reads it: with no light that is
/// `computeMultiscattering`, and `iridescenceFresnel` never reaches the
/// shader at all.
#[inline(never)]
fn iridescence_terms() -> (NodeRef, NodeRef, NodeRef) {
    let dot_nvi = normal_view().dot(position_view_direction()).clamp(0.0, 1.0);
    let eval = |base_f0: NodeRef| {
        call(
            &eval_iridescence(),
            vec![
                float(1.0),
                iridescence_ior(),
                dot_nvi.clone(),
                iridescence_thickness(),
                base_f0,
            ],
        )
    };
    let dielectric = eval(specular_color());
    let metallic = eval(diffuse_color().rgb());
    let fresnel = mix(dielectric.clone(), metallic.clone(), metalness());
    let f0_dielectric = schlick_to_f0(dielectric, float(1.0), dot_nvi.clone());
    let f0_metallic = schlick_to_f0(metallic, float(1.0), dot_nvi);
    (fresnel, f0_dielectric, f0_metallic)
}

/// `XYZ_TO_REC709`: three's row-major `mat3( … )` arguments, written out in
/// the column-major order WGSL's `mat3x3<f32>` constructor takes, which is
/// how the dump prints it.
fn xyz_to_rec709() -> NodeRef {
    join(
        Type::Mat3,
        vec![
            float(3.2404542),
            float(-0.9692660),
            float(0.0556434),
            float(-1.5371385),
            float(1.8760108),
            float(-0.2040259),
            float(-0.4985314),
            float(0.0415560),
            float(1.0572252),
        ],
    )
}

/// `Fresnel0ToIor( fresnel0 )` — `( 1 + sqrt( F0 ) ) / ( 1 - sqrt( F0 ) )`,
/// the IOR of an air-bounded dielectric with that normal-incidence
/// reflectance. Three does not handle `fresnel0 == 1`; its one caller clamps
/// to 0.9999 first.
fn fresnel0_to_ior(fresnel0: NodeRef) -> NodeRef {
    let sqrt_f0 = sqrt(fresnel0);
    vec3(1.0, 1.0, 1.0)
        .add(sqrt_f0.clone())
        .div(vec3(1.0, 1.0, 1.0).sub(sqrt_f0))
}

/// `IorToFresnel0( transmittedIor, incidentIor )` —
/// `( ( t - i ) / ( t + i ) ).pow2()`, which the builder emits as the ratio
/// in a temp of its own times itself.
fn ior_to_fresnel0(transmitted_ior: NodeRef, incident_ior: NodeRef) -> NodeRef {
    let r = transmitted_ior
        .clone()
        .sub(incident_ior.clone())
        .div(transmitted_ior.add(incident_ior));
    r.clone().mul(r)
}

/// `evalSensitivity( OPD, shift )` — Belcour and Barla's Fourier-space fit of
/// the XYZ colour matching functions, converted to linear sRGB. A plain JS
/// function in three, so it is inlined at its one use inside the `m` loop.
#[inline(never)]
fn eval_sensitivity(opd: NodeRef, shift: NodeRef) -> NodeRef {
    use std::f64::consts::PI;
    // `2 * PI * 1e-9` — the OPD is in nanometres.
    let phase = opd.mul(2.0 * PI * 1.0e-9);
    let val = vec3(5.4856e-13, 4.4201e-13, 5.2481e-13);
    let pos = vec3(1.6810e+06, 1.7953e+06, 2.2084e+06);
    let var = vec3(4.3278e+09, 9.3046e+09, 6.6121e+09);

    // The fourth, wider Gaussian, which only x carries. Its amplitude is
    // folded on the CPU, exactly as three writes it.
    let x = float(9.7470e-14 * (2.0 * PI * 4.5282e+09).sqrt())
        .mul(phase.clone().mul(2.2399e+06).add(shift.x()).cos())
        .mul(exp(phase.clone().mul(phase.clone()).mul(-4.5282e+09)));

    let xyz = val
        .mul(sqrt(var.clone().mul(2.0 * PI)))
        .mul(pos.mul(phase.clone()).add(shift).cos())
        .mul(exp(phase.clone().mul(phase).negate().mul(var)));
    let xyz = join(
        Type::Vec3,
        vec![xyz.clone().x().add(x), xyz.clone().y(), xyz.z()],
    )
    .div(1.0685e-7);

    xyz_to_rec709().mul(xyz)
}

/// `evalIridescence( { outsideIOR, eta2, cosTheta1, thinFilmThickness,
/// baseF0 } )` — the Airy-summed reflectance of a thin film over a base with
/// the given F0. Three gives it a layout, so it is a real WGSL `fn`, early
/// `return` and `m` loop included (`docs/nodes.md` §95).
fn eval_iridescence() -> Rc<FnDef> {
    thread_local! { static CELL: crate::nodes::node::Lazy<Rc<FnDef>> = const { crate::nodes::node::Lazy::new() }; }
    CELL.with(|c| {
        c.get(|| {
            shader_fn(
                None,
                vec![
                    ("outsideIOR", Type::F32),
                    ("eta2", Type::F32),
                    ("cosTheta1", Type::F32),
                    ("thinFilmThickness", Type::F32),
                    ("baseF0", Type::Vec3),
                ],
                Type::Vec3,
                eval_iridescence_body,
            )
        })
    })
}

/// The body of [`eval_iridescence`], statement for statement off three's
/// `evalIridescence`.
#[inline(never)]
fn eval_iridescence_body(args: &[NodeRef]) -> NodeRef {
    use std::f64::consts::PI;
    let (outside_ior, eta2, cos_theta1, thin_film_thickness, base_f0) = (
        args[0].clone(),
        args[1].clone(),
        args[2].clone(),
        args[3].clone(),
        args[4].clone(),
    );

    // Force the film's IOR to the outside medium's as the thickness
    // vanishes, so a zero-thickness film is a no-op.
    let iridescence_ior_value = mix(
        outside_ior.clone(),
        eta2,
        smoothstep(0.0, 0.03, thin_film_thickness.clone()),
    );

    // `cosTheta` on the base layer, by Snell's law.
    let eta = outside_ior.clone().div(iridescence_ior_value.clone());
    let sin_theta2_sq = eta
        .clone()
        .mul(eta)
        .mul(cos_theta1.clone().mul(cos_theta1.clone()).one_minus());
    let cos_theta2_sq = sin_theta2_sq.one_minus();

    // Total internal reflection: everything comes back.
    let tir = if_then(
        cos_theta2_sq.clone().less_than(float(0.0)),
        vec![return_statement(vec3(1.0, 1.0, 1.0))],
    );

    let cos_theta2 = sqrt(cos_theta2_sq);

    // First interface.
    let r0 = ior_to_fresnel0(iridescence_ior_value.clone(), outside_ior.clone());
    let r12 = phong::f_schlick(r0, float(1.0), cos_theta1);
    let t121 = r12.clone().one_minus();
    let phi12 = iridescence_ior_value
        .clone()
        .less_than(outside_ior)
        .select(float(PI), float(0.0));
    let phi21 = float(PI).sub(phi12);

    // Second interface; the 0.9999 guard keeps `Fresnel0ToIor` finite.
    let base_ior = fresnel0_to_ior(base_f0.clamp(0.0, 0.9999));
    let r1 = ior_to_fresnel0(
        base_ior.clone(),
        iridescence_ior_value.clone().to(Type::Vec3),
    );
    let r23 = phong::f_schlick(r1, float(1.0), cos_theta2.clone());
    let pi_or_zero = |c: NodeRef| {
        c.less_than(iridescence_ior_value.clone())
            .select(float(PI), float(0.0))
    };
    let phi23 = join(
        Type::Vec3,
        vec![
            pi_or_zero(base_ior.clone().x()),
            pi_or_zero(base_ior.clone().y()),
            pi_or_zero(base_ior.z()),
        ],
    );

    // Phase shift: `iridescenceIOR.mul( thinFilmThickness, cosTheta2, 2.0 )`.
    let opd = iridescence_ior_value
        .mul(thin_film_thickness)
        .mul(cos_theta2)
        .mul(2.0);
    let phi = phi21.to(Type::Vec3).add(phi23);

    // Compound terms.
    let r123 = r12.clone().mul(r23.clone()).clamp(1e-5, 0.9999);
    let r123_sqrt = sqrt(r123.clone());
    let rs = t121
        .clone()
        .mul(t121.clone())
        .mul(r23)
        .div(vec3(1.0, 1.0, 1.0).sub(r123));

    // m = 0, the DC term.
    let i = to_var(None, r12.add(rs.clone()));
    // m > 0, the pairs of diracs:
    // `Loop( { start: 1, end: 2, condition: '<=', name: 'm' }, … )`.
    let cm = to_var(None, rs.sub(t121));

    let body = {
        let (i, cm) = (i.clone(), cm.clone());
        loop_options("m", Type::I32, int(1), int(2), "<=", move |m| {
            let m = m.to(Type::F32);
            let sm = eval_sensitivity(m.clone().mul(opd), m.mul(phi)).mul(2.0);
            vec![
                cm.clone().assign(cm.clone().mul(r123_sqrt)),
                i.clone().assign(i.clone().add(cm.mul(sm))),
            ]
        })
    };

    // `toVar()` writes its initial value where the JS calls it, ahead of the
    // loop; the port's var would otherwise be first written at its first
    // read, inside the loop body, and reset on every iteration.
    let declarations = vec![i.clone(), cm.clone()];

    // Out-of-gamut colours can come out negative; clamp them.
    let mut statements = vec![tir];
    statements.extend(declarations);
    statements.push(body);
    block(statements, max(i, vec3(0.0, 0.0, 0.0)))
}
