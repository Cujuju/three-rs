//! Port of `three.js/examples/jsm/objects/WaterMesh.js` — a basic flat,
//! reflective water surface: a planar mirror ([`reflector()`]) distorted by
//! four scrolling taps of one normal map, with a sun highlight, a diffuse sun
//! term and a Fresnel mix between the water colour and the reflection.
//!
//! Upstream's `WaterMesh extends Mesh`; the port's [`Mesh`] is a constructor
//! returning a scene-graph [`ObjectRef`], so [`WaterMesh`] holds that node next to
//! the uniforms, which upstream keeps as fields of the mesh itself. Each
//! uniform is a [`SettableValue`]: `water.sunDirection.value.copy( sun )` is
//! `water.sun_direction.set( vec![ sun.x, sun.y, sun.z ] )`.
//!
//! The shader is upstream's node for node. `getNoise` is an inline `Fn()`,
//! which the port writes as a Rust function that builds the same nodes; the
//! `colorNode` is a `Fn()` called on the spot, which is the same thing.
//!
//! # Divergences
//!
//! * **`waterNormals` is a `Texture`.** Upstream's is a `TextureNode` whose
//!   `.value` can be swapped; the port stores the [`Texture`], so its image
//!   can change but the texture cannot be replaced.
//! * **No `isWaterMesh` flag.** Not ported, as `SkyMesh`'s is not.
//! * **`waterNormals` is required.** Upstream types it `?Texture` with a
//!   `null` default, but a `texture( null )` tap has nothing to sample;
//!   [`WaterMeshOptions::new`] takes the map.
//! * **`NodeMaterial`.** A bare `NodeMaterial` is unlit with no `colorNode`
//!   of its own, which the port's [`MeshBasicNodeMaterial`] is with its
//!   defaults, as for `SkyMesh`.

use crate::core::{BufferGeometry, ObjectRef};
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::math::{Color, Vector3};
use crate::nodes::node::SettableValue;
use crate::nodes::reflector_node::{reflector, ReflectorNode, ReflectorParameters};
use crate::nodes::tsl::{
    block, camera_position, camera_view_matrix, dot, float, inverse_sqrt, max, mix, position_world,
    reflect, texture_uv, time, to_const, to_var, uniform_settable, vec2, vec2_join, vec3,
};
use crate::nodes::{NodeRef, Type};
use crate::objects::Mesh;
use crate::textures::Texture;

use std::rc::Rc;

/// `WaterMesh~Options` — the constructor's options, with upstream's
/// defaults.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct WaterMeshOptions {
    /// `resolutionScale` — the mirror's render-target size relative to the
    /// drawing buffer. Default `0.5`.
    pub resolution_scale: f64,
    /// `waterNormals` — the water's normal map. Required here; see the
    /// module docs.
    pub water_normals: Texture,
    /// `alpha` — the material's opacity. Default `1`. Below `1` the material
    /// is transparent; at `1` it is opaque.
    pub alpha: f64,
    /// `size` — scales the world position the normal map is read at.
    /// Default `1`.
    pub size: f64,
    /// `sunColor` — default `0xffffff`.
    pub sun_color: Color,
    /// `sunDirection` — default `( 0.70707, 0.70707, 0 )`.
    pub sun_direction: Vector3,
    /// `waterColor` — default `0x7f7f7f`.
    pub water_color: Color,
    /// `distortionScale` — how far the normals push the reflection's uv.
    /// Default `20`.
    pub distortion_scale: f64,
    /// `side` — default [`Side::Front`].
    pub side: Side,
    /// `fog` — whether the scene's fog affects the water. Default `false`.
    pub fog: bool,
}

impl WaterMeshOptions {
    /// The options with every default and `water_normals` as the normal map.
    pub fn new(water_normals: Texture) -> Self {
        Self {
            resolution_scale: 0.5,
            water_normals,
            alpha: 1.0,
            size: 1.0,
            sun_color: Color::from_hex(0xffffff),
            sun_direction: Vector3::new(0.70707, 0.70707, 0.0),
            water_color: Color::from_hex(0x7f7f7f),
            distortion_scale: 20.0,
            side: Side::Front,
            fog: false,
        }
    }
}

/// `new WaterMesh( geometry, options )` — a basic flat, reflective water
/// effect.
///
/// References:
///
/// - [Flat mirror for three.js](https://github.com/Slayvin)
/// - [An implementation of water shader based on the flat mirror](https://home.adelphi.edu/~stemkoski/)
/// - [Water shader explanations in WebGL](http://29a.ch/slides/2012/webglwater/)
pub struct WaterMesh {
    /// The `Mesh` itself: the geometry with the water material, and the
    /// mirror's `target` as its child.
    pub mesh: ObjectRef,
    /// `water.waterNormals`'s map.
    pub water_normals: Texture,
    /// `water.alpha` — default `1`.
    pub alpha: SettableValue,
    /// `water.size` — default `1`.
    pub size: SettableValue,
    /// `water.sunColor` — linear RGB, default white.
    pub sun_color: SettableValue,
    /// `water.sunDirection` — default `( 0.70707, 0.70707, 0 )`. The shader
    /// uses it as given; the page normalises it.
    pub sun_direction: SettableValue,
    /// `water.waterColor` — linear RGB, default `0x7f7f7f`.
    pub water_color: SettableValue,
    /// `water.distortionScale` — default `20`.
    pub distortion_scale: SettableValue,
    /// The constructor's `mirrorSampler`: the `reflector()` whose target is a
    /// child of [`mesh`](Self::mesh).
    pub mirror_sampler: ReflectorNode,
}

/// The uniforms as nodes, for the shader.
struct Uniforms {
    alpha: NodeRef,
    size: NodeRef,
    sun_color: NodeRef,
    sun_direction: NodeRef,
    water_color: NodeRef,
    distortion_scale: NodeRef,
}

impl WaterMesh {
    /// `new WaterMesh( geometry, options )`.
    pub fn new(geometry: Rc<BufferGeometry>, options: WaterMeshOptions) -> Self {
        let color = |c: Color| vec![c.r, c.g, c.b];
        let v = &options.sun_direction;

        let (alpha, alpha_cell) = uniform_settable(Type::F32, vec![options.alpha]);
        let (size, size_cell) = uniform_settable(Type::F32, vec![options.size]);
        let (sun_color, sun_color_cell) = uniform_settable(Type::Vec3, color(options.sun_color));
        let (sun_direction, sun_direction_cell) = uniform_settable(Type::Vec3, vec![v.x, v.y, v.z]);
        let (water_color, water_color_cell) =
            uniform_settable(Type::Vec3, color(options.water_color));
        let (distortion_scale, distortion_scale_cell) =
            uniform_settable(Type::F32, vec![options.distortion_scale]);

        let uniforms = Uniforms {
            alpha,
            size,
            sun_color,
            sun_direction,
            water_color,
            distortion_scale,
        };

        // `reflector( { resolutionScale: options.resolutionScale ?? 0.5,
        // bounces: false } )`.
        let mut mirror_sampler = reflector(ReflectorParameters {
            resolution_scale: options.resolution_scale,
            bounces: false,
            ..ReflectorParameters::default()
        });

        let material = Self::material(&uniforms, &options, &mut mirror_sampler);
        let mesh = Mesh::new(geometry, material);

        // `this.add( mirrorSampler.target )`.
        mesh.add(&mirror_sampler.target());

        Self {
            mesh,
            water_normals: options.water_normals,
            alpha: alpha_cell,
            size: size_cell,
            sun_color: sun_color_cell,
            sun_direction: sun_direction_cell,
            water_color: water_color_cell,
            distortion_scale: distortion_scale_cell,
            mirror_sampler,
        }
    }

    /// `water.resolutionScale` — the mirror's render-target size relative to
    /// the drawing buffer. Default `0.5`.
    pub fn resolution_scale(&self) -> f64 {
        self.mirror_sampler.reflector().borrow().resolution_scale
    }

    /// `water.resolutionScale = value`: the mirror's next render is at the
    /// new size.
    pub fn set_resolution_scale(&self, value: f64) {
        self.mirror_sampler
            .reflector()
            .borrow_mut()
            .resolution_scale = value;
    }

    /// The `NodeMaterial` the constructor builds.
    fn material(
        u: &Uniforms,
        options: &WaterMeshOptions,
        mirror_sampler: &mut ReflectorNode,
    ) -> MeshBasicNodeMaterial {
        // `getNoise( positionWorld.xz.mul( this.size ) )`. The argument is
        // read four times, so three emits it as a `let` (§8, "Usage-promoted
        // temps"); so is every other `to_const` below.
        let noise = get_noise(
            &options.water_normals,
            to_const(None, position_world().xz().mul(u.size.clone())),
        );
        let surface_normal = to_const(
            None,
            noise.swizzle("xzy").mul(vec3(1.5, 1.0, 1.5)).normalize(),
        );

        let world_to_eye = to_const(None, camera_position().sub(position_world()));
        let inv_distance = to_const(
            None,
            inverse_sqrt(dot(world_to_eye.clone(), world_to_eye.clone())),
        );
        let eye_direction = to_const(None, world_to_eye.mul(inv_distance.clone()));

        let reflection = reflect(u.sun_direction.negate(), surface_normal.clone());
        let direction = max(0.0, dot(eye_direction.clone(), reflection));
        let specular_light = direction.pow(100.0).mul(u.sun_color.clone()).mul(2.0);
        let diffuse_light = max(dot(u.sun_direction.clone(), surface_normal.clone()), 0.0)
            .mul(u.sun_color.clone())
            .mul(0.5);

        // Rotate the surface tilt into the camera's horizontal frame so the
        // offset follows the view.
        let view_right = to_const(
            None,
            vec2_join(vec![
                camera_view_matrix().element(0).x(),
                camera_view_matrix().element(2).x(),
            ]),
        );
        let normal_tilt = to_const(
            None,
            vec2_join(vec![
                surface_normal
                    .x()
                    .mul(view_right.x())
                    .add(surface_normal.z().mul(view_right.y())),
                surface_normal
                    .z()
                    .mul(view_right.x())
                    .sub(surface_normal.x().mul(view_right.y())),
            ]),
        );

        let distortion = vec2_join(vec![normal_tilt.x().negate(), normal_tilt.y()])
            .mul(float(0.001).add(inv_distance))
            .mul(u.distortion_scale.clone());

        mirror_sampler.uv_node = mirror_sampler.uv_node.add(distortion);

        // Material

        let mut material = MeshBasicNodeMaterial::new();
        material.side = options.side;
        material.fog = options.fog;
        // `options.alpha !== undefined && options.alpha < 1.0`
        material.transparent = options.alpha < 1.0;

        material.opacity_node = Some(u.alpha.clone());

        // `colorNode = Fn( () => { … } )()`.
        let theta = to_const(None, max(dot(eye_direction, surface_normal), 0.0));
        let one_minus_theta = to_const(None, float(1.0).sub(theta.clone()));
        let one_minus_theta2 = to_const(None, one_minus_theta.mul(one_minus_theta.clone()));
        let reflectance = float(0.02).add(
            float(0.98).mul(
                one_minus_theta2
                    .mul(one_minus_theta2.clone())
                    .mul(one_minus_theta),
            ),
        );
        let scatter = u.water_color.mul(theta);
        let albedo = mix(
            diffuse_light.mul(0.3).add(scatter),
            mirror_sampler.node().rgb().add(specular_light),
            reflectance,
        );

        material.color_node = Some(albedo);
        material
    }
}

/// The inline `getNoise( [ uv ] )` Fn: four taps of the normal map at
/// different scales, each scrolling with `time` at its own rate, summed and
/// mapped to about `[ -1, 1 ]`.
fn get_noise(water_normals: &Texture, uv: NodeRef) -> NodeRef {
    let offset = time();

    let uv0 = to_var(
        None,
        uv.mul(1.0 / 103.0)
            .add(offset.mul(vec2(1.0 / 17.0, 1.0 / 29.0))),
    );
    let uv1 = to_var(
        None,
        uv.mul(1.0 / 107.0)
            .sub(offset.mul(vec2(-1.0 / 19.0, 1.0 / 31.0))),
    );
    let uv2 = to_var(
        None,
        uv.mul(vec2(1.0 / 8907.0, 1.0 / 9803.0))
            .add(offset.mul(vec2(1.0 / 101.0, 1.0 / 97.0))),
    );
    let uv3 = to_var(
        None,
        uv.mul(vec2(1.0 / 1091.0, 1.0 / 1027.0))
            .sub(offset.mul(vec2(1.0 / 109.0, -1.0 / 113.0))),
    );

    // `this.waterNormals.sample( uvN )`: an explicit uv, so no uv matrix.
    let sample0 = texture_uv(water_normals, uv0.clone());
    let sample1 = texture_uv(water_normals, uv1.clone());
    let sample2 = texture_uv(water_normals, uv2.clone());
    let sample3 = texture_uv(water_normals, uv3.clone());

    let noise = sample0.add(sample1).add(sample2).add(sample3);

    // The four `toVar()`s are declared in order before any tap reads one.
    block(vec![uv0, uv1, uv2, uv3], noise.mul(0.5).sub(1.0))
}
