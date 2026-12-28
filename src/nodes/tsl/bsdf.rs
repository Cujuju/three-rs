//! The GGX half of `three.js/src/nodes/functions/BSDF/`: `D_GGX`,
//! `V_GGX_SmithCorrelated`, `BRDF_GGX`, `DFGLUT` and `EnvironmentBRDF`.
//! `PhysicalLightingModel` (`src/materials/physical.rs`) calls these; a graph
//! can too.

use std::rc::Rc;

use super::*;
use crate::materials::dfg_lut::dfg_lut as dfg_lut_texture;
use crate::materials::phong::f_schlick;
use crate::nodes::node::{FnDef, Lazy};

/// `1 / Math.PI`.
const RECIPROCAL_PI: f64 = std::f64::consts::FRAC_1_PI;

/// `MathNode.js`' `EPSILON`.
const EPSILON: f64 = 1e-6;

/// `BRDF_GGX`'s roughness floor: "punctual lights need a minimum roughness to
/// show a highlight".
const MIN_PUNCTUAL_ROUGHNESS: f64 = 0.045;

/// `V_GGX_SmithCorrelated( { alpha, dotNL, dotNV } )` — the height-correlated
/// Smith visibility term. A layout function, emitted as
/// `fn V_GGX_SmithCorrelated`.
pub fn v_ggx_smith_correlated(
    alpha: impl Into<NodeRef>,
    dot_nl: impl Into<NodeRef>,
    dot_nv: impl Into<NodeRef>,
) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                Some("V_GGX_SmithCorrelated"),
                vec![
                    ("alpha", Type::F32),
                    ("dotNL", Type::F32),
                    ("dotNV", Type::F32),
                ],
                Type::F32,
                |args| {
                    let [alpha, dot_nl, dot_nv] = std::array::from_fn(|i| args[i].clone());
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
                    float(0.5).div(max(gv.add(gl), float(EPSILON)))
                },
            )
        })
    });
    call(&def, vec![alpha.into(), dot_nl.into(), dot_nv.into()])
}

/// `D_GGX( { alpha, dotNH } )` — the isotropic GGX normal distribution, with
/// `alpha` the squared roughness. A layout function, emitted as `fn D_GGX`.
pub fn d_ggx(alpha: impl Into<NodeRef>, dot_nh: impl Into<NodeRef>) -> NodeRef {
    thread_local! { static CELL: Lazy<Rc<FnDef>> = const { Lazy::new() }; }
    let def = CELL.with(|c| {
        c.get(|| {
            shader_fn(
                Some("D_GGX"),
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
    });
    call(&def, vec![alpha.into(), dot_nh.into()])
}

/// The inputs of [`brdf_ggx`]: three's `BRDF_GGX( { … } )` object.
///
/// Like every accessor read into a graph, a `None` direction is resolved when
/// [`brdf_ggx`] is called, before the material is known. Set both for an
/// orthographic camera or a material with its own normal node.
///
/// ```
/// use three_rs::nodes::tsl::{brdf_ggx, float, vec3, BrdfGgx};
///
/// let light = vec3(0.0, 0.0, 1.0);
/// let lobe = brdf_ggx(BrdfGgx {
///     view_direction: Some(vec3(0.6, 0.0, 0.8)),
///     ..BrdfGgx::new(light, vec3(0.04, 0.04, 0.04), float(1.0), float(0.5))
/// });
/// # let _ = lobe;
/// ```
#[derive(Clone, Debug)]
pub struct BrdfGgx {
    /// The direction from the surface towards the light, in view space.
    pub light_direction: NodeRef,
    /// Reflectance at normal incidence.
    pub f0: NodeRef,
    /// Reflectance at grazing incidence.
    pub f90: NodeRef,
    /// Perceptual roughness.
    pub roughness: NodeRef,
    /// `normalView`; `None` is the material's.
    pub normal_view: Option<NodeRef>,
    /// `viewDirection`; `None` is `positionViewDirection`.
    pub view_direction: Option<NodeRef>,
    /// `f` with `USE_IRIDESCENCE`: the thin-film Fresnel that
    /// [`iridescence`] blends the Schlick term towards.
    pub iridescence_fresnel: Option<NodeRef>,
    /// `USE_ANISOTROPY`: stretch the lobe along [`anisotropy_t`] by
    /// [`alpha_t`].
    pub anisotropic: bool,
}

impl BrdfGgx {
    /// The isotropic lobe about the material's own normal and view direction.
    pub fn new(
        light_direction: impl Into<NodeRef>,
        f0: impl Into<NodeRef>,
        f90: impl Into<NodeRef>,
        roughness: impl Into<NodeRef>,
    ) -> Self {
        Self {
            light_direction: light_direction.into(),
            f0: f0.into(),
            f90: f90.into(),
            roughness: roughness.into(),
            normal_view: None,
            view_direction: None,
            iridescence_fresnel: None,
            anisotropic: false,
        }
    }
}

/// `BRDF_GGX( { lightDirection, f0, f90, roughness, f, normalView,
/// viewDirection, USE_IRIDESCENCE, USE_ANISOTROPY } )` — GGX distribution,
/// Schlick Fresnel, height-correlated Smith visibility.
pub fn brdf_ggx(inputs: BrdfGgx) -> NodeRef {
    let BrdfGgx {
        light_direction,
        f0,
        f90,
        roughness,
        normal_view: normal,
        view_direction,
        iridescence_fresnel,
        anisotropic,
    } = inputs;
    let normal = normal.unwrap_or_else(normal_view);
    let view_direction = view_direction.unwrap_or_else(position_view_direction);

    let floored = max(roughness, float(MIN_PUNCTUAL_ROUGHNESS));
    let alpha = floored.clone().mul(floored);

    let half_dir = light_direction
        .clone()
        .add(view_direction.clone())
        .normalize();

    let dot_nl = normal.clone().dot(light_direction.clone()).clamp(0.0, 1.0);
    let dot_nv = normal.clone().dot(view_direction.clone()).clamp(0.0, 1.0);
    let dot_nh = normal.dot(half_dir.clone()).clamp(0.0, 1.0);
    let dot_vh = view_direction.clone().dot(half_dir.clone()).clamp(0.0, 1.0);

    let schlick = f_schlick(f0, f90, dot_vh);
    let f = match iridescence_fresnel {
        Some(fresnel) => mix(schlick, fresnel, iridescence()),
        None => schlick,
    };

    let (v, d) = if anisotropic {
        // The stretched axis is never sharper than the floored bitangent one.
        let clamped_alpha_t = max(alpha_t(), alpha.clone());
        (
            v_ggx_smith_correlated_anisotropic(
                clamped_alpha_t.clone(),
                alpha.clone(),
                anisotropy_t().dot(view_direction.clone()),
                anisotropy_b().dot(view_direction),
                anisotropy_t().dot(light_direction.clone()),
                anisotropy_b().dot(light_direction),
                dot_nv,
                dot_nl,
            ),
            d_ggx_anisotropic(
                clamped_alpha_t,
                alpha,
                dot_nh,
                anisotropy_t().dot(half_dir.clone()),
                anisotropy_b().dot(half_dir),
            ),
        )
    } else {
        (
            v_ggx_smith_correlated(alpha.clone(), dot_nl, dot_nv),
            d_ggx(alpha, dot_nh),
        )
    };

    f.mul(v).mul(d)
}

/// `DFGLUT( { roughness, dotNV } )` — the split-sum scale (`x`) and bias (`y`)
/// from three's 16×16 half-float table.
pub fn dfg_lut(roughness: impl Into<NodeRef>, dot_nv: impl Into<NodeRef>) -> NodeRef {
    texture_uv(
        &dfg_lut_texture(),
        join(Type::Vec2, vec![roughness.into(), dot_nv.into()]),
    )
    .xy()
}

/// `EnvironmentBRDF( { dotNV, specularColor, specularF90, roughness } )` — the
/// split-sum specular reflectance, `specularColor * DFG.x + specularF90 *
/// DFG.y`.
pub fn environment_brdf(
    dot_nv: impl Into<NodeRef>,
    specular_color: impl Into<NodeRef>,
    specular_f90: impl Into<NodeRef>,
    roughness: impl Into<NodeRef>,
) -> NodeRef {
    let fab = dfg_lut(roughness, dot_nv);
    specular_color
        .into()
        .mul(fab.x())
        .add(specular_f90.into().mul(fab.y()))
}
