//! Port of `three.js/examples/jsm/utils/ImpostorAtlas.js` — the views of an
//! object baked into atlases, drawn by [`Impostor`](crate::addons::objects::Impostor)s:
//! `azimuths` views around the y axis of the object for each elevation, one
//! column per azimuth and one row per elevation.
//!
//! Each atlas is one output of the bake, written in one render with MRT through
//! the materials of the object, so alpha tests and custom nodes are evaluated
//! as in the regular draws:
//!
//! * `albedo`: the diffuse color of the material, the coverage of the views in
//!   alpha,
//! * `normal`: the shading normal in the space of the object, encoded in
//!   `[ 0, 1 ]`,
//! * custom outputs, see [`ImpostorAtlasOptions::outputs`].
//!
//! The views are multisampled, the texels around the silhouettes are filled
//! with the nearest colors and the atlases have mipmaps.
//!
//! The atlas is baked before it is drawn while
//! [`needs_update`](ImpostorAtlas::needs_update) is set, or by
//! [`ImpostorAtlas::bake`]. Its [material](ImpostorAtlas::material) reads the
//! views with [`ImpostorAtlas::sample`], on a card that turns about the y axis
//! of the object toward the camera and tilts with the elevation of the view.
//!
//! # Divergences
//!
//! * **When it bakes.** Upstream's `Impostor.onBeforeRender` calls
//!   `atlas.bake()`. A hook of the port gets `&Renderer` and cannot render, so
//!   the bake is an `updateBefore` of the card's position node and of the
//!   atlases' textures, which the renderer runs at the same moment: before the
//!   draw resolves its bindings.
//! * **The atlases' textures** are made with the atlas, one transparent texel
//!   each, and resized by the bake, where upstream swaps the value of its
//!   texture nodes. A texture node of the port names one texture.
//! * **The layout and the options of the bake** are given to the constructor.
//!   Upstream reads them from fields it asks not to change once the atlas is
//!   used.
//! * **`screenRadius` and `shadowScreenRadius`** are read by the meshlet
//!   drawing pipelines only, which the port does not have.
//! * **`dispose()`** is dropping the atlas and its impostors.

use std::cell::{Cell, OnceCell, Ref, RefCell, RefMut};
use std::f64::consts::PI;
use std::rc::Rc;

use super::impostor_utils::{impostor_blend_linear, ImpostorBlendInputs};
use crate::cameras::OrthographicCamera;
use crate::core::{BoundingSphere, BufferGeometry, ObjectRef};
use crate::materials::{MeshBasicNodeMaterial, Side};
use crate::math::{Box3, Color, ColorSpace, Matrix4, Vector3};
use crate::nodes::frame::register_texture_update;
use crate::nodes::node::{CustomNode, SettableValue};
use crate::nodes::tsl::{
    block, camera_position, camera_projection_matrix, camera_view_matrix, cross, custom,
    diffuse_color, dpdx, dpdy, float, floor, fract, if_then, int, length, max, mix, mod_float,
    model_world_matrix_inverse, normal_local, normal_world, position_previous, screen_coordinate,
    smoothstep, step, texture_grad, texture_load, to_const, to_var, transform_normal_to_view,
    uniform_array_live, uniform_settable, varying_property, vec2, vec2_join, vec3_join, vec4,
    vec4_join, vertex_index, UniformArray,
};
use crate::nodes::{mrt, MrtNode, NodeBuilder, NodeRef, NodeUpdate, NodeUpdateType, Type};
use crate::objects::{Mesh, QuadMesh, Scene};
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{MinFilter, Texture, TextureFilter, TextureType};

/// The texels around the silhouettes are filled with the nearest colors up to
/// this distance, so the mipmaps don't blend the background into the edges.
const FILL_RADII: [i32; 4] = [1, 2, 4, 8];

/// The vertices of the card, two triangles: x from -1 to 1, y from 0 to 1.
const CARD_VERTICES: i32 = 6;

/// A TSL function that blends the views nearest to the camera into the value of
/// an output.
pub type ImpostorBlendNode = Rc<dyn Fn(&ImpostorBlendInputs) -> NodeRef>;

/// The varying of the card with the views nearest to the camera: x the view, y
/// its blend with the next view, z the row, w the height on the card.
fn v_tile() -> NodeRef {
    varying_property("vImpostorTile", Type::Vec4, false)
}

/// The varying of the card with the coordinate on it.
fn v_quad() -> NodeRef {
    varying_property("vImpostorUv", Type::Vec2, false)
}

/// The layout of the views and the options of the bake, with three's defaults.
#[derive(Clone)]
pub struct ImpostorAtlasOptions {
    /// The number of views around the y axis of the object. 8 by default.
    pub azimuths: u32,
    /// The number of rows of views, evenly spaced from the horizon to
    /// `max_elevation`. 3 by default.
    pub elevations: u32,
    /// The elevation of the highest row of views in radians. 0.8 by default.
    pub max_elevation: f64,
    /// The function that blends the views nearest to the camera into the value
    /// of an output: [`impostor_blend_linear`], the default,
    /// [`impostor_blend_dither`](super::impostor_blend_dither), or a custom one,
    /// which reads the views with [`ImpostorAtlas::sample_row`].
    pub impostor_blend_node: ImpostorBlendNode,
    /// The width of a view in texels; the height follows the aspect of the
    /// object. 128 by default.
    pub tile_width: u32,
    /// The samples of the multisampled views. 4 by default.
    pub samples: u32,
    /// Custom outputs, evaluated in the materials of the object. None by
    /// default.
    pub outputs: MrtNode,
    /// The alpha test of the default material. 0.5 by default.
    pub alpha_test: f64,
}

impl Default for ImpostorAtlasOptions {
    fn default() -> Self {
        Self {
            azimuths: 8,
            elevations: 3,
            max_elevation: 0.8,
            impostor_blend_node: Rc::new(impostor_blend_linear),
            tile_width: 128,
            samples: 4,
            outputs: MrtNode::default(),
            alpha_test: 0.5,
        }
    }
}

/// The two views of a row nearest to the azimuth of the camera, from
/// [`ImpostorAtlas::sample_row`].
pub struct ImpostorViews {
    /// The value of the output in the first view.
    pub value_a: NodeRef,
    /// The value of the output in the next view.
    pub value_b: NodeRef,
    /// The coverage of the first view.
    pub alpha_a: NodeRef,
    /// The coverage of the next view.
    pub alpha_b: NodeRef,
}

/// What the bake reads and writes. Apart from [`ImpostorAtlas`] because the
/// nodes of the card hold it, and the atlas holds those.
struct Bake {
    object: ObjectRef,
    azimuths: u32,
    elevations: Vec<f64>,
    tile_width: u32,
    samples: u32,
    outputs: MrtNode,
    needs_update: Cell<bool>,
    /// The atlases by output name, `albedo` and `normal` first.
    atlases: Vec<(String, RenderTarget)>,
    center: Cell<Vector3>,
    half_width: Cell<f64>,
    half_heights: RefCell<Vec<f64>>,
    tile_size: Cell<(u32, u32)>,
    bounding_sphere: Rc<Cell<BoundingSphere>>,
    center_uniform: SettableValue,
    half_width_uniform: SettableValue,
    tile_size_uniform: SettableValue,
}

/// `ImpostorAtlas._getFrame()` — the frame of the views as uniforms, updated by
/// the bake: materials built before a bake follow it.
#[derive(Clone)]
struct Frame {
    center: NodeRef,
    half_width: NodeRef,
    half_heights: UniformArray,
    anchors: UniformArray,
    tile_size: NodeRef,
}

/// `new ImpostorAtlas( object )`: the views of an object around its y axis,
/// baked into one atlas per output for [`Impostor`](crate::addons::objects::Impostor)s
/// to draw.
pub struct ImpostorAtlas {
    bake: Rc<Bake>,
    frame: Frame,
    impostor_blend_node: ImpostorBlendNode,
    alpha_test: f64,
    position_node: NodeRef,
    /// `_emptyTexture`, for an output that is not baked.
    empty: Texture,
    material: OnceCell<RefCell<MeshBasicNodeMaterial>>,
    card: OnceCell<Rc<BufferGeometry>>,
}

/// `float` elements, four floats each, as a uniform array wants them.
fn padded(values: impl Iterator<Item = f64>) -> Vec<f64> {
    values.flat_map(|value| [value, 0.0, 0.0, 0.0]).collect()
}

impl ImpostorAtlas {
    /// The atlas of `object`: its meshes in the space of the object. Instanced
    /// meshes are baked as one instance. The views are baked by
    /// [`bake`](Self::bake), or before the atlas is drawn the first time.
    pub fn new(object: &ObjectRef) -> Self {
        Self::with_options(object, ImpostorAtlasOptions::default())
    }

    /// [`new`](Self::new) with the fields upstream sets on the atlas before it
    /// is used.
    pub fn with_options(object: &ObjectRef, options: ImpostorAtlasOptions) -> Self {
        // `_getElevations()`: from the horizon to the highest one.
        let rows = options.elevations.max(1);
        let elevations: Vec<f64> = (0..rows)
            .map(|i| match rows {
                1 => 0.0,
                _ => f64::from(i) / f64::from(rows - 1) * options.max_elevation,
            })
            .collect();

        let atlases: Vec<_> = ["albedo", "normal"]
            .into_iter()
            .chain(
                options
                    .outputs
                    .names()
                    .filter(|name| !matches!(*name, "albedo" | "normal")),
            )
            .map(|name| (name.to_string(), atlas_target(name)))
            .collect();

        // The cards are culled by the bounds of the object until the views are
        // baked.
        let mut bounds = Box3::default();
        bounds.set_from_object(object, false);
        let sphere = bounds.get_bounding_sphere();

        let (center, center_uniform) = uniform_settable(Type::Vec3, vec![0.0; 3]);
        let (half_width, half_width_uniform) = uniform_settable(Type::F32, vec![0.0]);
        let (tile_size, tile_size_uniform) = uniform_settable(Type::Vec2, vec![0.0; 2]);

        let bake = Rc::new(Bake {
            object: object.clone(),
            azimuths: options.azimuths,
            elevations,
            tile_width: options.tile_width,
            samples: options.samples,
            outputs: options.outputs,
            needs_update: Cell::new(true),
            atlases,
            center: Cell::new(Vector3::ZERO),
            half_width: Cell::new(0.0),
            half_heights: RefCell::new(vec![0.0; rows as usize]),
            tile_size: Cell::new((0, 0)),
            bounding_sphere: Rc::new(Cell::new(BoundingSphere {
                center: sphere.center,
                radius: sphere.radius,
            })),
            center_uniform,
            half_width_uniform,
            tile_size_uniform,
        });
        for (_, target) in &bake.atlases {
            register_texture_update(target.texture().id(), &bake);
        }

        let half_heights = {
            let bake = bake.clone();
            uniform_array_live(rows as usize, move || {
                padded(bake.half_heights.borrow().iter().copied())
            })
        };
        let anchors = {
            let bake = bake.clone();
            uniform_array_live(rows as usize, move || padded(bake.row_anchors()))
        };
        let frame = Frame {
            center,
            half_width,
            half_heights,
            anchors,
            tile_size,
        };

        Self {
            position_node: custom(Card {
                bake: bake.clone(),
                frame: frame.clone(),
            }),
            bake,
            frame,
            impostor_blend_node: options.impostor_blend_node,
            alpha_test: options.alpha_test,
            empty: Texture::new(1, 1, Some(vec![0; 4])),
            material: OnceCell::new(),
            card: OnceCell::new(),
        }
    }

    /// `atlas.object` — the object baked into the views.
    pub fn object(&self) -> &ObjectRef {
        &self.bake.object
    }

    /// `atlas.needsUpdate` — whether the views are baked again before the atlas
    /// is drawn next.
    pub fn needs_update(&self) -> bool {
        self.bake.needs_update.get()
    }

    /// `atlas.needsUpdate = true`, after a change of the object.
    pub fn set_needs_update(&self) {
        self.bake.needs_update.set(true);
    }

    /// `atlas.textures[ name ]` — the atlas of an output, `None` where the bake
    /// has no such output. Transparent until the views are baked.
    pub fn texture(&self, name: &str) -> Option<Texture> {
        let (_, target) = self.bake.atlases.iter().find(|(n, _)| n == name)?;
        Some(target.texture())
    }

    /// `atlas.center` — the center of the views in the space of the object.
    /// Updated by the bake.
    pub fn center(&self) -> Vector3 {
        self.bake.center.get()
    }

    /// `atlas.halfWidth` — the half width of the views, the distance of the
    /// object to the y axis through the center. Updated by the bake.
    pub fn half_width(&self) -> f64 {
        self.bake.half_width.get()
    }

    /// `atlas.halfHeights` — the half height of the views of each elevation.
    /// Updated by the bake.
    pub fn half_heights(&self) -> Vec<f64> {
        self.bake.half_heights.borrow().clone()
    }

    /// `atlas.tileSize` — the size of a view in texels. Updated by the bake.
    pub fn tile_size(&self) -> (u32, u32) {
        self.bake.tile_size.get()
    }

    /// `atlas.boundingSphere` — the bounding sphere of the views in the space
    /// of the object. Updated by the bake.
    pub fn bounding_sphere(&self) -> BoundingSphere {
        self.bake.bounding_sphere.get()
    }

    /// `atlas.bake( renderer )` — bakes the views of the object and resets
    /// [`needs_update`](Self::needs_update). The materials sampling the atlases
    /// follow.
    pub fn bake(&self, renderer: &mut Renderer) {
        self.bake.run(renderer);
    }

    fn material_cell(&self) -> &RefCell<MeshBasicNodeMaterial> {
        self.material
            .get_or_init(|| RefCell::new(self.card_material(self.create_material())))
    }

    /// `atlas.material` — the material of the impostors, a standard material
    /// showing the baked albedo and normals by default, alpha-tested with alpha
    /// to coverage. An impostor has the material as it was when the impostor
    /// was made.
    pub fn material(&self) -> Ref<'_, MeshBasicNodeMaterial> {
        self.material_cell().borrow()
    }

    /// The [material](Self::material), to change before the impostors are made.
    pub fn material_mut(&self) -> RefMut<'_, MeshBasicNodeMaterial> {
        self.material_cell().borrow_mut()
    }

    /// `atlas.material = material`. One without a position node gets the one of
    /// the card, and one without a shadow side casts its shadow from both.
    pub fn set_material(&self, material: MeshBasicNodeMaterial) {
        let material = self.card_material(material);
        *self.material_cell().borrow_mut() = material;
    }

    /// The setter of `atlas.material`: the card faces the camera and the light,
    /// so its shadow is cast by its front, not by the side opposite to the
    /// material.
    fn card_material(&self, mut material: MeshBasicNodeMaterial) -> MeshBasicNodeMaterial {
        if material.position_node.is_none() {
            material.position_node = Some(self.position_node.clone());
            material.set_needs_update();
        }
        if material.shadow_side.is_none() {
            material.shadow_side = Some(Side::Double);
            material.set_needs_update();
        }
        material
    }

    /// `ImpostorAtlas._createMaterial()`.
    fn create_material(&self) -> MeshBasicNodeMaterial {
        let mut material = MeshBasicNodeMaterial::standard(Color::new(1.0, 1.0, 1.0), 1.0, 0.0);
        material.color_node = Some(self.sample("albedo"));
        material.normal_node = Some(transform_normal_to_view(
            self.sample("normal").xyz().mul(2.0).sub(1.0).normalize(),
        ));
        material.alpha_test = self.alpha_test;

        // With MSAA, the edges of the views are antialiased instead of cut by
        // the alpha test.
        material.alpha_to_coverage = true;
        material
    }

    /// `atlas.sample( name )` — the value of an output of the bake for the
    /// current fragment of the impostor: the views nearest to the camera,
    /// blended. The `albedo` output has the blended coverage in its alpha. Only
    /// valid in the materials of impostors.
    pub fn sample(&self, name: &str) -> NodeRef {
        (self.impostor_blend_node)(&ImpostorBlendInputs {
            atlas: self,
            name,
            row: v_tile().z(),
            blend: v_tile().y(),
        })
    }

    /// `atlas.sampleRow( name, row )` — the two views of a row nearest to the
    /// azimuth of the camera, for the current fragment of the impostor. Only
    /// valid in the materials of impostors.
    pub fn sample_row(&self, name: &str, row: impl Into<NodeRef>) -> ImpostorViews {
        let rows = self.bake.elevations.len() as f64;
        let azimuths = f64::from(self.bake.azimuths);
        let grid = vec2(azimuths, rows);
        let row = row.into().min(rows - 1.0);

        // The index of the view, rounded: the interpolation of the varying can
        // return 6.9999 for 7, and the next view would be the eighth column,
        // past the views, instead of the first.
        let view = floor(v_tile().x().add(0.5));

        // The height in the view of the row: the height on the quad above the
        // anchor, at the size of the view in the world. The views are stored
        // from the top, the quad covers the views of two rows, and outside of a
        // view nothing is seen.
        let half_height = self.frame.half_heights.element_x(row.to(Type::I32));
        let height = v_tile()
            .w()
            .sub(self.frame.anchors.element_x(row.to(Type::I32)));
        let y = float(0.5).sub(height.div(half_height.mul(2.0)));
        let inside = step(0.0, &y).mul(step(&y, 1.0));

        // The texels at the borders of a view, half a texel inside.
        let border = vec2(0.5, 0.5).div(&self.frame.tile_size);
        let in_view = vec2_join(vec![v_quad().x(), y]).clamp(&border, vec2(1.0, 1.0).sub(&border));
        let uv_a = vec2_join(vec![view.clone(), row.clone()])
            .add(&in_view)
            .div(&grid);
        let uv_b = vec2_join(vec![mod_float(view.add(1.0), azimuths), row])
            .add(&in_view)
            .div(&grid);

        // The derivatives in the view, the views change between neighbor
        // fragments.
        let to_view = vec2_join(vec![float(1.0), float(-0.5).div(half_height)]).div(&grid);
        let gx = vec2_join(vec![dpdx(v_quad().x()), dpdx(v_tile().w())]).mul(&to_view);
        let gy = vec2_join(vec![dpdy(v_quad().x()), dpdy(v_tile().w())]).mul(&to_view);

        let tap =
            |map: &Texture, uv: &NodeRef| texture_grad(map, uv.clone(), gx.clone(), gy.clone());
        let albedo_map = &self.map("albedo");
        let albedo_a = tap(albedo_map, &uv_a);
        let albedo_b = tap(albedo_map, &uv_b);
        let (value_a, value_b) = if name == "albedo" {
            (albedo_a.clone(), albedo_b.clone())
        } else {
            let map = &self.map(name);
            (tap(map, &uv_a), tap(map, &uv_b))
        };

        ImpostorViews {
            value_a,
            value_b,
            alpha_a: albedo_a.a().mul(&inside),
            alpha_b: albedo_b.a().mul(&inside),
        }
    }

    fn map(&self, name: &str) -> Texture {
        self.texture(name).unwrap_or_else(|| self.empty.clone())
    }

    /// The geometry of the cards, made from `corners` the first time: the
    /// bounding sphere is the one of the atlas, for the frustum culling.
    pub(crate) fn card_geometry(&self, corners: fn() -> BufferGeometry) -> Rc<BufferGeometry> {
        self.card
            .get_or_init(|| {
                let mut geometry = corners();
                geometry.shared_bounding_sphere = Some(self.bake.bounding_sphere.clone());
                Rc::new(geometry)
            })
            .clone()
    }
}

/// The filled atlas of an output, with mipmaps, before the bake.
fn atlas_target(name: &str) -> RenderTarget {
    let target = RenderTarget::new_with_options(
        1,
        1,
        RenderTargetOptions {
            texture_type: TextureType::UnsignedByte,
            samples: 0,
            depth_buffer: false,
            min_filter: TextureFilter::Linear,
            mag_filter: TextureFilter::Linear,
        },
    )
    .expect("three-rs: an UnsignedByteType target is always renderable");
    target.set_texture_name(0, name);
    target.set_generate_mipmaps(true);
    let texture = target.texture();
    texture.set_min_filter(MinFilter::LinearMipmapLinear);
    texture.set_color_space(match name {
        "albedo" => ColorSpace::Srgb,
        _ => ColorSpace::NoColorSpace,
    });
    texture.set_anisotropy(4);
    target
}

/// `ImpostorAtlas._getCardNodes().positionNode` — the position of the card in
/// the space of the object, turned toward the camera (or facing the light in
/// orthographic projections like shadow maps). It assigns the varyings
/// [`ImpostorAtlas::sample`] reads, and `normalLocal`.
struct Card {
    bake: Rc<Bake>,
    frame: Frame,
}

impl CustomNode for Card {
    fn type_name(&self) -> &'static str {
        "ImpostorCard"
    }

    fn node_type(&self) -> Type {
        Type::Vec3
    }

    /// The `position` var is read once.
    fn is_cacheable(&self) -> bool {
        false
    }

    fn setup(&self, _builder: &NodeBuilder) -> NodeRef {
        let Frame {
            center,
            half_width,
            half_heights,
            anchors,
            ..
        } = &self.frame;
        let azimuths = f64::from(self.bake.azimuths);
        let elevations = &self.bake.elevations;
        let rows = elevations.len();
        let first_elevation = elevations[0];
        let row_scale = if rows > 1 {
            (rows - 1) as f64 / (elevations[rows - 1] - elevations[0])
        } else {
            0.0
        };

        // The direction to the camera in the space of the object, the view
        // direction of orthographic cameras like the cameras of shadow passes.
        let perspective = camera_projection_matrix().element(3).w().less_than(0.5);
        let view_backward = vec3_join(
            (0..3)
                .map(|column| camera_view_matrix().element(column).z())
                .collect(),
        );
        let to_camera = perspective.select(
            model_world_matrix_inverse()
                .mul(vec4_join(vec![camera_position(), float(1.0)]))
                .xyz()
                .sub(center),
            model_world_matrix_inverse()
                .mul(vec4_join(vec![view_backward, float(0.0)]))
                .xyz(),
        );
        let forward = to_camera.normalize();

        // The corners of the two triangles of the card: x from -1 to 1, y from
        // 0 to 1.
        let corner = vertex_index().modulo(CARD_VERTICES);
        let is_one_of = |corners: [i32; 3]| {
            corner
                .equal(corners[0])
                .or(corner.equal(corners[1]))
                .or(corner.equal(corners[2]))
        };
        let x = is_one_of([1, 2, 4]).select(float(1.0), float(-1.0));
        let y = is_one_of([2, 4, 5]).select(float(1.0), float(0.0));

        let flat = to_var(None, max(length(to_camera.xz()), 1e-6));
        let right = vec3_join(vec![to_camera.z(), float(0.0), to_camera.x().negate()]).div(&flat);
        let up = cross(&forward, &right);

        // The views baked around the y axis and the rows of their elevations.
        let turn = to_var(
            None,
            to_camera
                .x()
                .atan2(to_camera.z())
                .mul(azimuths / (2.0 * PI))
                .add(azimuths),
        );
        let row = to_var(
            None,
            to_camera
                .y()
                .atan2(&flat)
                .sub(first_elevation)
                .mul(row_scale)
                .clamp(0.0, (rows - 1) as f64),
        );
        let row_a = to_const(None, floor(&row).to(Type::I32));
        let row_b = row_a.add(1).min(int(rows as i64 - 1));

        // The views of the two rows keep their size in the world and are moved
        // to the anchor of the impostor seen from the camera: a view stretched
        // to the height between the rows would move the foot of a tree up or
        // down by the difference of their heights. The card covers the views of
        // both rows.
        let anchor = center.y().mul(&flat).div(max(length(&to_camera), 1e-6));
        let shift_a = anchors.element_x(row_a.clone()).sub(&anchor);
        let shift_b = anchors.element_x(row_b.clone()).sub(&anchor);
        let half_a = half_heights.element_x(row_a);
        let half_b = half_heights.element_x(row_b);
        let bottom = shift_a.sub(&half_a).min(shift_b.sub(&half_b));
        let top = max(shift_a.add(half_a), shift_b.add(half_b));
        let height = mix(bottom, top, &y);

        let tile = v_tile().assign(vec4_join(vec![
            mod_float(floor(&turn), azimuths),
            fract(&turn),
            row.clone(),
            height.add(anchor),
        ]));
        let quad = v_quad().assign(vec2_join(vec![x.mul(0.5).add(0.5), y]));

        // The card seen by the camera stands in front of the object, half its
        // width toward the camera, scaled about the camera so it covers the same
        // pixels: through the middle of the object, the bottom of the views, the
        // front of the foot, would be under the ground and hidden by it. In
        // orthographic projections like the shadow maps the card stands behind
        // the object, half its width away from the light, so the two cards don't
        // cross and the card seen by the camera isn't shadowed by its own
        // impostor. Its foot stays at the foot of the object: pushed back there,
        // it would be under the ground in front of it, which would hide the
        // shadow of the trunk from the light.
        let point = to_var(
            None,
            center.add(right.mul(x.mul(half_width))).add(up.mul(height)),
        );
        let eye = center.add(&to_camera);
        let scale = max(
            float(1.0).sub(half_width.div(max(length(&to_camera), 1e-6))),
            0.5,
        );
        let position = to_var(
            None,
            perspective.select(
                eye.add(point.sub(&eye).mul(scale)),
                point.sub(forward.mul(half_width.mul(smoothstep(
                    0.0,
                    center.y().mul(1.2),
                    point.y(),
                )))),
            ),
        );

        let mut statements = vec![
            flat,
            turn,
            row,
            tile,
            quad,
            point,
            position.clone(),
            // The card faces the camera.
            normal_local().assign(forward),
        ];

        // The velocity of the point of the card in the world: the card has no
        // positions of its own, the previous position would be the origin of the
        // object, and temporal effects would reproject far off.
        if crate::nodes::builder::current_context(|cx| cx.needs_previous_data) {
            statements.push(position_previous().assign(position.clone()));
        }

        block(statements, position)
    }

    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Object
    }

    fn update_before(&self, renderer: &mut Renderer) -> bool {
        self.bake.update_before(renderer)
    }
}

/// `Impostor.onBeforeRender()`: `if ( atlas.needsUpdate === true ) atlas.bake(
/// renderer )`.
impl NodeUpdate for Bake {
    fn update_before_type(&self) -> NodeUpdateType {
        NodeUpdateType::Object
    }

    fn update_before(&self, renderer: &mut Renderer) -> bool {
        let baked = self.needs_update.get();
        if baked {
            self.run(renderer);
        }
        baked
    }
}

impl Bake {
    /// `ImpostorAtlas._getRowAnchors()` — the height of the center above the
    /// anchor of the impostor seen at the elevation of each row, the anchor
    /// being the point of the y axis through the center at the origin of the
    /// object, like the foot of a tree. The views of the rows are drawn at the
    /// height they would have in the world, moved so the anchor stays where it
    /// is seen from the camera.
    fn row_anchors(&self) -> impl Iterator<Item = f64> + '_ {
        let y = self.center.get().y;
        self.elevations
            .iter()
            .map(move |elevation| y * elevation.cos())
    }

    /// The meshes of the object, in its space.
    fn scene(&self) -> Scene {
        self.object.update_world_matrix(true, true);
        let mut inverse = self.object.borrow().matrix_world;
        inverse.invert();

        let scene = Scene::new();
        self.object.traverse(&mut |child| {
            let child = child.borrow();
            if !child.is_mesh() || !child.visible {
                return;
            }
            let Some(geometry) = child.payload.geometry() else {
                return;
            };
            let mesh = match child.payload.material_array() {
                [] => Mesh::new(geometry.clone(), child.payload.material().map(baked_copy)),
                materials => Mesh::with_materials(
                    geometry.clone(),
                    materials.iter().map(baked_copy).collect(),
                ),
            };
            {
                let mut mesh = mesh.borrow_mut();
                mesh.matrix_auto_update = false;
                let mut matrix = Matrix4::identity();
                matrix.multiply_matrices(&inverse, &child.matrix_world);
                mesh.matrix = matrix;
                mesh.frustum_culled = false;
            }
            scene.add(&mesh);
        });
        scene.update_matrix_world();
        scene
    }

    /// `ImpostorAtlas.bake( renderer )`.
    fn run(&self, renderer: &mut Renderer) {
        self.needs_update.set(false);

        let scene = self.scene();

        // The frame of the views: the vertical axis through the center of the
        // bounds, the largest distance of the vertices to the axis and the half
        // heights of the views at each elevation.
        let vertices = vertices(&scene);
        let mut bounds = Box3::default();
        bounds.make_empty();
        for vertex in &vertices {
            bounds.expand_by_point(vertex);
        }
        let center = bounds.get_center();
        let half_y = (bounds.max.y - bounds.min.y) / 2.0;
        let radius = vertices.iter().fold(0.0_f64, |radius, vertex| {
            radius.max((vertex.x - center.x).hypot(vertex.z - center.z))
        });

        let half_width = radius * 1.02 + 1e-4;
        let half_heights: Vec<f64> = self
            .elevations
            .iter()
            .map(|elevation| (half_y * elevation.cos() + radius * elevation.sin()) * 1.02 + 1e-4)
            .collect();
        let tallest = half_heights.iter().copied().fold(f64::MIN, f64::max);

        // The views keep the aspect of the tallest view.
        let tile_width = self.tile_width;
        let tile_height =
            ((f64::from(tile_width) * tallest / half_width + 0.5).floor() as u32).max(4);
        let width = self.azimuths * tile_width;
        let height = self.elevations.len() as u32 * tile_height;

        // The views, multisampled.
        let views = RenderTarget::new_with_options(
            width,
            height,
            RenderTargetOptions {
                texture_type: TextureType::HalfFloat,
                samples: self.samples,
                depth_buffer: true,
                min_filter: TextureFilter::Nearest,
                mag_filter: TextureFilter::Nearest,
            },
        )
        .expect("three-rs: a HalfFloatType target is always renderable");
        views.set_count(self.atlases.len());
        for (i, (name, _)) in self.atlases.iter().enumerate() {
            views.set_texture_name(i, name);
        }

        // The bake can run in another render call, like a shadow pass drawing
        // the impostor the first time: its state is saved and restored, and its
        // custom render object function is not used by the views.
        let mut renderer = renderer.background_bake_state();
        renderer.auto_clear = false;
        renderer.set_clear_color(Color::new(0.0, 0.0, 0.0), 0.0);

        // The outputs: written fragments are covered, the normals in the space
        // of the object, which is the world space of the bake.
        let mut outputs = mrt(vec![(
            "albedo",
            vec4_join(vec![diffuse_color().rgb(), float(1.0)]),
        )]);
        outputs.set_deferred("normal", || {
            vec4_join(vec![normal_world().mul(0.5).add(0.5), float(1.0)])
        });
        renderer.set_mrt(Some(outputs.merge(&self.outputs)));

        renderer.set_render_target(Some(views.clone()));
        renderer.clear(true, true);

        views.set_scissor_test(true);

        let distance = half_width.hypot(half_y) * 2.0 + 1.0;
        let mut camera = OrthographicCamera::new(
            -half_width,
            half_width,
            1.0,
            -1.0,
            distance * 0.25,
            distance * 2.0,
        );
        for (row, (elevation, half_height)) in self.elevations.iter().zip(&half_heights).enumerate()
        {
            camera.top = *half_height;
            camera.bottom = -half_height;
            camera.update_projection_matrix();

            for view in 0..self.azimuths {
                let azimuth = f64::from(view) / f64::from(self.azimuths) * PI * 2.0;
                let mut position = Vector3::new(
                    azimuth.sin() * elevation.cos(),
                    elevation.sin(),
                    azimuth.cos() * elevation.cos(),
                );
                position.multiply_scalar(distance).add(&center);
                camera.object.position = position;
                camera.look_at(&center);
                camera.update_matrix_world();

                let (x, y) = (view * tile_width, row as u32 * tile_height);
                let (x, y) = (f64::from(x), f64::from(y));
                let (w, h) = (f64::from(tile_width), f64::from(tile_height));
                views.set_viewport(x, y, w, h);
                views.set_scissor(x, y, w, h);

                renderer.render(&scene, &mut camera);
            }
        }

        renderer.set_mrt(None);

        // The coverage of the multisampled views is resolved into the alpha of
        // the albedo, the outputs are divided by it.
        let textures = views.textures();
        for (i, (_, atlas)) in self.atlases.iter().enumerate() {
            let mut material = MeshBasicNodeMaterial::new();
            material.fragment_node = Some(resolve(
                &textures[i],
                &textures[0],
                (tile_width, tile_height),
                i == 0,
            ));
            atlas.set_size(width, height);
            renderer.set_render_target(Some(atlas.clone()));
            renderer.render_quad(&QuadMesh::new(material));
        }

        // The frame of the views; the uniforms of materials already sampling
        // the views follow it.
        self.center.set(center);
        self.half_width.set(half_width);
        *self.half_heights.borrow_mut() = half_heights;
        self.tile_size.set((tile_width, tile_height));
        self.bounding_sphere.set(BoundingSphere {
            center,
            radius: half_width.hypot(tallest),
        });

        self.center_uniform.set(vec![center.x, center.y, center.z]);
        self.half_width_uniform.set(vec![half_width]);
        self.tile_size_uniform
            .set(vec![f64::from(tile_width), f64::from(tile_height)]);
    }
}

/// A material of the object, for a mesh of the bake's scene. The two draw the
/// same way, so it keeps the id.
fn baked_copy(material: &MeshBasicNodeMaterial) -> MeshBasicNodeMaterial {
    let mut copy = material.clone();
    copy.id = material.id.share();
    copy
}

/// The vertices of the meshes of the bake's scene, in the space of the object.
fn vertices(scene: &Scene) -> Vec<Vector3> {
    let mut vertices = Vec::new();
    for mesh in scene.node.children() {
        let mesh = mesh.borrow();
        let position = mesh
            .payload
            .geometry()
            .and_then(|geometry| geometry.get_attribute("position"));
        if let Some(position) = position {
            vertices.extend((0..position.count()).map(|i| {
                let mut vertex = position.get_vector3(i);
                vertex.apply_matrix4(&mesh.matrix);
                vertex
            }));
        }
    }
    vertices
}

/// The fragment node of the quad that fills an atlas from a resolved view
/// texture, `source`, of `albedo`'s coverage.
fn resolve(
    source: &Texture,
    albedo_view: &Texture,
    (tile_width, tile_height): (u32, u32),
    is_albedo: bool,
) -> NodeRef {
    let tile = vec2(f64::from(tile_width), f64::from(tile_height));

    let pixel = floor(screen_coordinate().xy());
    let coverage = texture_load(albedo_view, pixel.clone()).a();
    let value = to_var(
        None,
        texture_load(source, pixel.clone()).div(max(&coverage, 1e-4)),
    );

    // The empty texels take the nearest covered texels of the same view.
    let low = floor(pixel.div(&tile)).mul(&tile);
    let high = low.add(tile).sub(1.0);
    let sum = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    let weight = to_var(None, float(0.0));

    let mut fill = vec![sum.clone(), weight.clone()];
    for radius in FILL_RADII {
        let mut ring = Vec::new();
        for y in -1..=1 {
            for x in -1..=1 {
                let offset = vec2(f64::from(x * radius), f64::from(y * radius));
                let neighbor = to_const(None, pixel.add(offset).clamp(&low, &high).to(Type::IVec2));
                let neighbor_coverage = texture_load(albedo_view, neighbor.clone()).a();
                let w = step(0.02, &neighbor_coverage);
                ring.push(
                    sum.add_assign(
                        texture_load(source, neighbor)
                            .div(max(neighbor_coverage, 1e-4))
                            .mul(&w),
                    ),
                );
                ring.push(weight.add_assign(w));
            }
        }
        fill.push(if_then(weight.equal(0.0), ring));
    }
    fill.push(value.assign(sum.div(max(weight, 1.0))));

    // The albedo keeps the coverage.
    let result = if is_albedo {
        vec4_join(vec![value.rgb(), coverage.clone()])
    } else {
        value.clone()
    };
    block(vec![value, if_then(coverage.less_than(0.02), fill)], result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Object3D;
    use crate::materials::{setup, SetupContext};
    use crate::nodes::tsl::{color, lod_dither, uniform_value};
    use std::collections::HashMap;

    /// The body of a module's `main`, less its empty lines, with every local
    /// and uniform numbered by its first use.
    ///
    /// Inside a `Fn` three keeps what is read twice in a `let nodeConst`, the
    /// port in a `nodeVar`, so the two are one kind of name here; a `let`
    /// starts a new one, as three numbers them again in each block.
    fn body(wgsl: &str) -> Vec<String> {
        let mut names: HashMap<String, String> = HashMap::new();
        let mut count = 0;
        wgsl.lines()
            .skip_while(|line| !line.starts_with("fn main("))
            .skip_while(|line| *line != "\t// code")
            .skip(1)
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| {
                let mut out = String::new();
                let mut rest = line;
                if let Some(definition) = line.strip_prefix("let ") {
                    names.remove(definition.split(' ').next().unwrap());
                    rest = definition;
                }
                while let Some(at) = rest.find("node") {
                    out.push_str(&rest[..at]);
                    rest = &rest[at..];
                    let end = rest
                        .find(|c: char| !c.is_ascii_alphanumeric())
                        .unwrap_or(rest.len());
                    let name = names.entry(rest[..end].to_string()).or_insert_with(|| {
                        count += 1;
                        format!("#{count}")
                    });
                    out.push_str(name);
                    rest = &rest[end..];
                }
                out + rest
            })
            .collect()
    }

    /// The bodies up to the first line that starts with one of `until`.
    #[track_caller]
    fn assert_body(port: &str, three: &str, until: &[&str]) {
        let part = |wgsl| -> String {
            body(wgsl)
                .into_iter()
                .take_while(|line| !until.iter().any(|end| line.starts_with(end)))
                .map(|line| line + "\n")
                .collect()
        };
        let (port, three) = (part(port), part(three));
        assert!(three.lines().count() > 10);
        assert_eq!(port, three, "\n{port}\n--- three ---\n{three}");
    }

    fn program(material: &MeshBasicNodeMaterial) -> crate::nodes::NodeProgram {
        NodeBuilder::new().build(&setup(material, &SetupContext::default(), None))
    }

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!(
                "../../../tests/fixtures/webgpu_lod_transition/",
                $name,
                ".wgsl"
            ))
        };
    }

    /// The two quads that fill `albedo` and `normal`, against r188's.
    #[test]
    fn the_atlases_are_filled_as_three_does() {
        let texture = || Texture::new(1, 1, Some(vec![0; 4]));
        let (albedo, normal) = (texture(), texture());
        let mut material = MeshBasicNodeMaterial::new();

        material.fragment_node = Some(resolve(&albedo, &albedo, (128, 244), true));
        assert_body(
            &program(&material).fragment_wgsl,
            fixture!("resolve_albedo.fragment"),
            &[],
        );
        material.fragment_node = Some(resolve(&normal, &albedo, (128, 244), false));
        assert_body(
            &program(&material).fragment_wgsl,
            fixture!("resolve_normal.fragment"),
            &[],
        );
    }

    /// The card and the views it samples, against the page's impostor: the
    /// vertex stage to the end of the position node, the fragment stage to the
    /// end of the diffuse color, with `lodDither()` and the alpha test under
    /// alpha to coverage.
    #[test]
    fn the_impostor_matches_three() {
        let atlas = ImpostorAtlas::new(&Object3D::default().into_node());
        let mut material = atlas.material_mut();
        let albedo = material.color_node.take().unwrap();
        let tint = uniform_value(Type::F32, vec![1.0]);
        material.color_node = Some(vec4_join(vec![
            mix(albedo.rgb(), color(0x4070d8), tint),
            albedo.a(),
        ]));
        material.mask_node = Some(lod_dither());

        let program = program(&material);
        assert_body(
            &program.vertex_wgsl,
            fixture!("impostor.vertex"),
            &["normalLocal", "positionLocal = #"],
        );
        let fragment = |wgsl: &str| wgsl.replace("fn33(", "fn0(");
        assert_body(
            &fragment(&program.fragment_wgsl),
            &fragment(fixture!("impostor.fragment")),
            &["Metalness", "EmissiveColor"],
        );
    }

    /// `_getElevations()` with one row, and outputs that are not baked.
    #[test]
    fn layouts() {
        let object = Object3D::default().into_node();
        let atlas = ImpostorAtlas::with_options(
            &object,
            ImpostorAtlasOptions {
                elevations: 1,
                outputs: mrt(vec![("emissive", float(0.0))]),
                ..Default::default()
            },
        );
        assert_eq!(atlas.bake.elevations, [0.0]);
        assert!(atlas.texture("emissive").is_some());
        assert!(atlas.texture("normal").is_some());
        assert!(atlas.texture("roughness").is_none());

        let elevations = ImpostorAtlas::new(&object).bake.elevations.clone();
        assert_eq!(elevations, [0.0, 0.4, 0.8]);
    }

    /// The setter of `atlas.material` fills in the card's position node and
    /// the shadow side, and leaves what is set.
    #[test]
    fn the_material_setter() {
        let atlas = ImpostorAtlas::new(&Object3D::default().into_node());
        atlas.set_material(MeshBasicNodeMaterial::new());
        assert!(atlas.material().position_node.is_some());
        assert_eq!(atlas.material().shadow_side, Some(Side::Double));

        let mut material = MeshBasicNodeMaterial::new();
        material.shadow_side = Some(Side::Back);
        atlas.set_material(material);
        assert_eq!(atlas.material().shadow_side, Some(Side::Back));
    }
}
