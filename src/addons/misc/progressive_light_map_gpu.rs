//! Port of `three.js/examples/jsm/misc/ProgressiveLightMapGPU.js`.

use std::rc::Rc;

use crate::addons::libs::{potpack, PotpackBox};
use crate::core::{BufferAttribute, ObjectRef};
use crate::geometries::plane_geometry;
use crate::materials::{MeshBasicNodeMaterial, MeshPhongNodeMaterial, Side};
use crate::math::{Color, Vector3};
use crate::nodes::node::{SettableValue, Type};
use crate::nodes::tsl::{
    float, mix, output_property, texture_uv, to_var, uniform_settable, uv, uv1, vec2, vec2_join,
    vec4_join,
};
use crate::nodes::NodeRef;
use crate::objects::{Mesh, Scene};
use crate::renderer::{IntoSceneCamera, RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Texture, TextureType};

/// One light-mapped object.
struct LightMapContainer {
    object: ObjectRef,
    /// The object's two uv-space materials, `uv_materials[ i ]` reading light
    /// map `i`. During [`ProgressiveLightMap::update`] the one in use changes
    /// places with the object's own.
    uv_materials: [MeshPhongNodeMaterial; 2],
}

/// Progressive Light Map Accumulator, by [zalo](https://github.com/zalo/).
///
/// To use, construct a `ProgressiveLightMap`, give it the semi-static objects
/// and the lights once with
/// [`add_objects_to_light_map`](Self::add_objects_to_light_map), and then call
/// [`update`](Self::update) every frame to accumulate lighting samples. The
/// light maps apply to the objects from the start, so jittering the lights
/// between updates gives soft shadows and ambient occlusion in texture space.
///
/// Each update draws every object into its place in the light map, with a phong
/// material whose vertices sit at their `uv1`, and mixes the lighting into the
/// last update's map with a weight of `1 / blend_window`.
///
/// # What differs from three
///
/// - The renderer is an argument of `update`, not of the constructor.
/// - Three keeps one uv-space material and one blur material and points their
///   `texture()` node at the map it is not drawing into. A node in the port
///   cannot be re-pointed, so there are two of each, one per map, and an update
///   picks. The maps alternate in three's order, and the objects show
///   `_progressiveLightMap2`, as three's do: it is drawn by every other update.
/// - A material belongs to its object here, so each object has its own copies
///   of the uv-space materials.
/// - `polygonOffset` on the blurring plane is not ported (no material has it
///   yet). It does nothing there: the plane is drawn first, at depth 1, and
///   writes no depth.
/// - `material.dithering = true` is not set. No r188 node material reads it.
/// - The maps are always `FloatType`; three takes `HalfFloatType` on a phone.
///   The device needs `FLOAT32_FILTERABLE`, which the renderer asks for.
/// - There is no `dispose()`: dropping the value frees what three's does.
pub struct ProgressiveLightMap {
    /// The side-long dimension of the total light map.
    pub resolution: u32,
    light_map_containers: Vec<LightMapContainer>,
    scene: Scene,
    buffer1_active: bool,
    label_mesh: Option<ObjectRef>,
    /// `_blurringPlane`, one per map it reads.
    blurring_planes: Option<[ObjectRef; 2]>,
    /// `_progressiveLightMap1` and `_progressiveLightMap2`.
    progressive_light_maps: [RenderTarget; 2],
    averaging_window: SettableValue,
    uv_materials: [MeshPhongNodeMaterial; 2],
}

impl Default for ProgressiveLightMap {
    /// Three's default resolution of 1024.
    fn default() -> Self {
        Self::new(1024)
    }
}

impl ProgressiveLightMap {
    /// `new ProgressiveLightMap( renderer, resolution )`.
    pub fn new(resolution: u32) -> Self {
        let scene = Scene::new();
        scene.node.borrow_mut().name = "Progressive Light Map".to_string();

        // Create the Progressive LightMap Texture
        let progressive_light_maps = [(); 2].map(|()| {
            RenderTarget::new_with_options(
                resolution,
                resolution,
                RenderTargetOptions {
                    texture_type: TextureType::Float,
                    ..RenderTargetOptions::default()
                },
            )
            .expect("three-rs: Float is a colour type")
        });
        progressive_light_maps[1].texture().set_channel(1);

        let (averaging_window, averaging_window_value) = uniform_settable(Type::F32, vec![100.0]);
        let uv_materials = [0, 1].map(|i| {
            uv_material(
                &progressive_light_maps[i].texture(),
                averaging_window.clone(),
            )
        });

        Self {
            resolution,
            light_map_containers: Vec::new(),
            scene,
            buffer1_active: false,
            label_mesh: None,
            blurring_planes: None,
            progressive_light_maps,
            averaging_window: averaging_window_value,
            uv_materials,
        }
    }

    /// The map the objects show: `_progressiveLightMap2.texture`, which is
    /// what every light-mapped material's `light_map` is.
    pub fn light_map(&self) -> Texture {
        self.progressive_light_maps[1].texture()
    }

    /// `addObjectsToLightMap( objects )` — sets these objects' materials'
    /// light maps and gives their geometries a `uv1` that is their place in
    /// the light map. Lights move to the internal scene, so they no longer
    /// light the one they came from.
    ///
    /// A geometry shared with another object is copied first, where three
    /// writes `uv1` into the shared one.
    pub fn add_objects_to_light_map(&mut self, objects: &[ObjectRef]) {
        // Prepare list of UV bounding boxes for packing later...
        let mut uv_boxes = Vec::new();

        let padding = 3.0 / f64::from(self.resolution);

        for (ob, object) in objects.iter().enumerate() {
            // If this object is a light, simply add it to the internal scene
            if object.borrow().is_light {
                self.scene.node.attach(object);
                continue;
            }

            let has = |name: &str| {
                object
                    .borrow()
                    .geometry()
                    .is_some_and(|geometry| geometry.has_attribute(name))
            };
            if !has("uv") {
                eprintln!("THREE.ProgressiveLightMap: All lightmap objects need uvs.");
                continue;
            }
            if !has("normal") {
                eprintln!("THREE.ProgressiveLightMap: All lightmap objects need normals.");
                continue;
            }

            if self.blurring_planes.is_none() {
                self.initialize_blur_plane();
            }

            // Apply the lightmap to the object
            {
                let mut object = object.borrow_mut();
                if let Some(material) = object.payload.material_mut() {
                    material.light_map = Some(self.light_map());
                }
                object.cast_shadow = true;
                object.receive_shadow = true;
                object.render_order = 1000.0 + ob as f64;
            }

            // Prepare UV boxes for potpack (potpack will update x and y)
            uv_boxes.push(PotpackBox {
                w: 1.0 + padding * 2.0,
                h: 1.0 + padding * 2.0,
                index: ob,
                x: 0.0,
                y: 0.0,
            });

            self.light_map_containers.push(LightMapContainer {
                object: object.clone(),
                uv_materials: self.uv_materials.clone(),
            });
        }

        // Pack the objects' lightmap UVs into the same global space
        let dimensions = potpack(&mut uv_boxes);
        for uv_box in &uv_boxes {
            let mut object = objects[uv_box.index].borrow_mut();
            let mesh = object
                .payload
                .mesh_mut()
                .expect("three-rs: a light-mapped object is a mesh");
            let uv = mesh.geometry.get_attribute("uv").expect("checked above");
            let uv1 = (0..uv.count())
                .flat_map(|i| {
                    [
                        (uv.get_x(i) + uv_box.x + padding) / dimensions.w,
                        1.0 - (uv.get_y(i) + uv_box.y + padding) / dimensions.h,
                    ]
                })
                .map(|v| v as f32)
                .collect::<Vec<_>>();
            Rc::make_mut(&mut mesh.geometry).set_attribute("uv1", BufferAttribute::new(uv1, 2));
        }
    }

    /// `update( camera, blendWindow, blurEdges )` — renders each object into
    /// its place in the light map. Three's defaults are a `blend_window` of
    /// 100 and `blur_edges` on.
    ///
    /// * `camera` - The camera the scene is rendered with: the highlights are
    ///   baked from where it is.
    /// * `blend_window` - When above 1, samples accumulate over time.
    /// * `blur_edges` - Whether to fix uv edges by blurring.
    pub fn update<'a>(
        &mut self,
        renderer: &mut Renderer,
        camera: impl IntoSceneCamera<'a>,
        blend_window: f64,
        blur_edges: bool,
    ) {
        let Some(blurring_planes) = &self.blurring_planes else {
            return;
        };

        // Ping-pong two surface buffers for reading/writing
        let (active, inactive) = if self.buffer1_active { (0, 1) } else { (1, 0) };

        // Store the original Render Target
        let current_render_target = renderer.render_target();

        // Three allocates a render target's texture when something first reads
        // it, cleared; the port when something first draws into it. The first
        // update reads a map nothing has drawn.
        if !self.progressive_light_maps[inactive].texture().has_gpu() {
            renderer.init_render_target(&self.progressive_light_maps[inactive]);
        }

        // The blurring plane applies blur to the seams of the lightmap
        for (i, plane) in blurring_planes.iter().enumerate() {
            plane.borrow_mut().visible = blur_edges && i == inactive;
        }

        // Steal the Object3D from the real world to our special dimension
        let old_scenes: Vec<_> = self
            .light_map_containers
            .iter()
            .map(|container| {
                let old_scene = container.object.parent();
                self.scene.node.attach(&container.object);
                old_scene
            })
            .collect();

        // Set each object's material to the UV Unwrapped Surface Mapping Version
        self.averaging_window.set(vec![blend_window]);
        let old_frustum_culled: Vec<_> = self
            .light_map_containers
            .iter_mut()
            .map(|container| {
                container.swap_material(inactive);
                std::mem::replace(&mut container.object.borrow_mut().frustum_culled, false)
            })
            .collect();

        // Render the object's surface maps
        renderer.set_render_target(Some(self.progressive_light_maps[active].clone()));

        self.buffer1_active = !self.buffer1_active;
        renderer.render(&self.scene, camera);

        // Restore the object's Real-time Material and add it back to the original world
        for ((container, old_scene), frustum_culled) in self
            .light_map_containers
            .iter_mut()
            .zip(old_scenes)
            .zip(old_frustum_culled)
        {
            container.object.borrow_mut().frustum_culled = frustum_culled;
            container.swap_material(inactive);
            match old_scene {
                Some(old_scene) => {
                    old_scene.attach(&container.object);
                }
                None => {
                    container.object.remove_from_parent();
                }
            }
        }

        // Restore the original Render Target
        renderer.set_render_target(current_render_target);
    }

    /// `showDebugLightmap( visible, position )` — draws the light map in the
    /// main scene. Call this after adding the objects to it.
    ///
    /// * `visible` - Whether the debug plane should be visible
    /// * `position` - Where the debug plane should be drawn
    pub fn show_debug_lightmap(&mut self, visible: bool, position: Option<Vector3>) {
        let Some(container) = self.light_map_containers.first() else {
            eprintln!(
                "THREE.ProgressiveLightMap: Call .showDebugLightmap() after adding the objects."
            );
            return;
        };

        let label_mesh = self.label_mesh.get_or_insert_with(|| {
            let mut label_material = MeshBasicNodeMaterial::new();
            label_material.color_node = Some(texture_uv(
                &self.progressive_light_maps[0].texture(),
                uv().flip_y(),
            ));
            label_material.side = Side::Double;

            let label_mesh = Mesh::new(Rc::new(plane_geometry(100.0, 100.0, 1, 1)), label_material);
            label_mesh.borrow_mut().position.y = 250.0;
            if let Some(parent) = container.object.parent() {
                parent.add(&label_mesh);
            }
            label_mesh
        });

        let mut label_mesh = label_mesh.borrow_mut();
        if let Some(position) = position {
            label_mesh.position = position;
        }
        label_mesh.visible = visible;
    }

    /// `_initializeBlurPlane()`.
    fn initialize_blur_plane(&mut self) {
        let geometry = Rc::new(plane_geometry(1.0, 1.0, 1, 1));
        let planes = [0, 1].map(|i| {
            let material =
                blur_material(&self.progressive_light_maps[i].texture(), self.resolution);
            let plane = Mesh::new(geometry.clone(), material);
            {
                let mut plane = plane.borrow_mut();
                plane.name = "Blurring Plane".to_string();
                plane.frustum_culled = false;
                plane.render_order = 0.0;
            }
            self.scene.add(&plane);
            plane
        });
        self.blurring_planes = Some(planes);
    }

    /// The uv-space and blurring materials that read `_progressiveLightMap1`,
    /// for the dump gate in `tests/nodes_display_wgsl.rs`.
    #[doc(hidden)]
    pub fn materials(&self) -> (MeshPhongNodeMaterial, MeshBasicNodeMaterial) {
        (
            self.uv_materials[0].clone(),
            blur_material(&self.progressive_light_maps[0].texture(), self.resolution),
        )
    }
}

impl LightMapContainer {
    /// Exchange the object's material with `uv_materials[ i ]`.
    fn swap_material(&mut self, i: usize) {
        if let Some(material) = self.object.borrow_mut().payload.material_mut() {
            std::mem::swap(material, &mut self.uv_materials[i]);
        }
    }
}

/// `( coord - 0.5 ) * 2` as a clip-space position at the far plane.
fn clip_position(coord: NodeRef) -> NodeRef {
    vec4_join(vec![
        coord.sub(vec2(0.5, 0.5)).mul(2.0),
        float(1.0),
        float(1.0),
    ])
}

/// `_uvMat`: phong lighting drawn at the object's place in the light map,
/// mixed into the `previous` map.
fn uv_material(previous: &Texture, averaging_window: NodeRef) -> MeshPhongNodeMaterial {
    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
    material.vertex_node = Some(clip_position(uv1().flip_y()));
    material.output_node = Some(mix(
        texture_uv(previous, uv1()),
        output_property(),
        float(1.0).div(averaging_window),
    ));
    material
}

/// `blurMaterial`: the `previous` map, averaged over the eight points half a
/// texel around each pixel. It fills what no object covers, so a filtered read
/// at a uv seam meets the object's own light rather than black.
fn blur_material(previous: &Texture, resolution: u32) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_node = Some(clip_position(uv()));

    let uv_node = to_var(None, uv().flip_y());
    let pixel_offset = to_var(None, float(0.5).div(float(f64::from(resolution))));

    let plus = || pixel_offset.clone();
    let minus = || pixel_offset.negate();
    let zero = || float(0.0);
    let sample = |x: NodeRef, y: NodeRef| texture_uv(previous, uv_node.add(vec2_join(vec![x, y])));

    material.fragment_node = Some(
        sample(plus(), zero())
            .add(sample(zero(), plus()))
            .add(sample(zero(), minus()))
            .add(sample(minus(), zero()))
            .add(sample(plus(), plus()))
            .add(sample(minus(), plus()))
            .add(sample(plus(), minus()))
            .add(sample(minus(), minus()))
            .div(8.0),
    );
    material.depth_write = false;
    material
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::DirectionalLight;
    use crate::objects::Group;

    fn plane() -> ObjectRef {
        Mesh::new(
            Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
            MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff)),
        )
    }

    fn uv1(object: &ObjectRef) -> Vec<[f64; 2]> {
        let object = object.borrow();
        let uv1 = object.geometry().unwrap().get_attribute("uv1").unwrap();
        (0..uv1.count())
            .map(|i| [uv1.get_x(i), uv1.get_y(i)])
            .collect()
    }

    /// Two planes behind a light, which takes an index but no box. The values
    /// are three's formula over potpack's two boxes, one on top of the other.
    #[test]
    fn objects_get_their_place_in_the_map() {
        let mut map = ProgressiveLightMap::new(64);
        let light = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
        let world = Group::new();
        world.add(&light);
        let (a, b) = (plane(), plane());
        world.add(&a);
        world.add(&b);
        map.add_objects_to_light_map(&[light.clone(), a.clone(), b.clone()]);

        // The light has left the world for the internal scene; the meshes
        // only visit it.
        assert!(ObjectRef::ptr_eq(&light.parent().unwrap(), &map.scene.node));
        assert!(ObjectRef::ptr_eq(&a.parent().unwrap(), &world));

        assert_eq!(a.borrow().render_order, 1001.0);
        assert_eq!(b.borrow().render_order, 1002.0);
        for object in [&a, &b] {
            let object = object.borrow();
            assert!(object.cast_shadow && object.receive_shadow);
            let light_map = object.payload.material().unwrap().light_map.clone();
            assert_eq!(light_map.unwrap().channel(), 1);
        }

        // Every corner inside the map, and the two objects apart by the
        // padding of each.
        let (a, b) = (uv1(&a), uv1(&b));
        let padding = 3.0 / 64.0;
        for [x, y] in a.iter().chain(&b) {
            assert!((0.0..=1.0).contains(x) && (0.0..=1.0).contains(y));
        }
        let span = |uv: &[[f64; 2]], axis: usize| {
            let values = uv.iter().map(|v| v[axis]);
            (
                values.clone().fold(f64::INFINITY, f64::min),
                values.fold(f64::NEG_INFINITY, f64::max),
            )
        };
        let apart = (0..2).any(|axis| {
            let ((a0, a1), (b0, b1)) = (span(&a, axis), span(&b, axis));
            let gap = (b0 - a1).max(a0 - b1);
            let side = 2.0 * (1.0 + 2.0 * padding);
            (gap - 2.0 * padding / side).abs() < 1e-6
        });
        assert!(apart, "{a:?} {b:?}");
    }

    /// Three warns and goes on to the next object.
    #[test]
    fn an_object_without_uvs_is_left_alone() {
        let object = plane();
        {
            let mut object = object.borrow_mut();
            let geometry = &mut object.mesh_mut().unwrap().geometry;
            Rc::make_mut(geometry).delete_attribute("uv");
        }
        let mut map = ProgressiveLightMap::new(64);
        map.add_objects_to_light_map(std::slice::from_ref(&object));

        assert!(map.light_map_containers.is_empty());
        let object = object.borrow();
        assert!(!object.geometry().unwrap().has_attribute("uv1"));
        assert!(object.payload.material().unwrap().light_map.is_none());
    }

    /// `material.lightMap` is on the map it was given, and the object's own
    /// geometry is the one written when it is shared.
    #[test]
    fn a_shared_geometry_is_copied() {
        let geometry = Rc::new(plane_geometry(1.0, 1.0, 1, 1));
        let mesh = |geometry: &Rc<_>| {
            Mesh::new(
                Rc::clone(geometry),
                MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff)),
            )
        };
        let (a, b) = (mesh(&geometry), mesh(&geometry));
        let mut map = ProgressiveLightMap::new(64);
        map.add_objects_to_light_map(&[a.clone(), b.clone()]);

        assert_ne!(uv1(&a), uv1(&b));
        assert!(!geometry.has_attribute("uv1"));
    }
}
