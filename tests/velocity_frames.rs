//! `VelocityNode`, over frames: the `velocity` MRT output is zero on the
//! first frame an object and a camera are seen, carries the screen-space
//! motion on the frame after one of them moves, and is zero again once they
//! hold still. A skinned mesh moves through its bones (`positionPrevious`
//! skinned with last frame's bones), an instance through its matrix, and a
//! projection override is what the camera history records.
//!
//! `webgpu_postprocessing_motion_blur`'s graded frame is a first frame, where
//! every velocity is zero, so the motion itself is checked here.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::cameras::RenderCamera;
use three_rs::core::BufferAttribute;
use three_rs::geometries::plane_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::Matrix4;
use three_rs::nodes::mrt;
use three_rs::nodes::tsl::{block, instance, output_property, position_local, texture_uv, uv};
use three_rs::nodes::velocity::velocity;
use three_rs::objects::{
    BatchedMesh, Bone, InstancedBufferAttribute, InstancedMesh, Skeleton, SkinnedMesh,
};
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::textures::TextureType;
use three_rs::{Mesh, PerspectiveCamera, QuadMesh, Renderer, RendererParameters, Scene, Vector3};

const SIZE: u32 = 8;

/// `1 / ( 5 tan 30° )`: the NDC distance one world unit at `z = 0` spans for
/// a 60° camera five units back.
const ONE_UNIT_NDC: f32 = 0.346_410_16;

struct Rig {
    renderer: Renderer,
    target: RenderTarget,
    velocity: three_rs::Texture,
    scene: Scene,
    camera: PerspectiveCamera,
}

impl Rig {
    /// A fresh scene and camera on `renderer`. Velocity history is keyed by
    /// object and camera, so the new ones start from their first frame.
    fn new(renderer: Renderer, scene: Scene) -> Self {
        let mut options = RenderTargetOptions::default();
        options.texture_type = TextureType::HalfFloat;
        let target = RenderTarget::new_with_options(SIZE, SIZE, options)
            .expect("HalfFloatType is a colour type");
        let velocity = target.add_texture("velocity");

        let mut camera = PerspectiveCamera::new(60.0, 1.0, 0.1, 100.0);
        camera.node.borrow_mut().position.set(0.0, 0.0, 5.0);
        camera.look_at(&Vector3::ZERO);

        Self {
            renderer,
            target,
            velocity,
            scene,
            camera,
        }
    }

    /// One display frame: `PassNode.updateBefore()` — the scene into the
    /// target with `mrt( { output, velocity } )` — then the velocity
    /// attachment's centre texel, sampled into a probe target, then a quad to
    /// the screen. The port has no animation loop; a render to the screen is
    /// what closes a frame, and the camera history rolls once per frame.
    fn frame(&mut self) -> [f32; 2] {
        self.frame_with_writes().0
    }

    fn frame_with_writes(&mut self) -> ([f32; 2], u64) {
        self.renderer.set_render_target(Some(self.target.clone()));
        self.renderer.set_mrt(Some(mrt(vec![
            ("output", output_property()),
            ("velocity", velocity()),
        ])));
        self.renderer.render(&self.scene, &mut self.camera);
        let writes = self.renderer.info().build.buffers_written;
        self.renderer.set_mrt(None);

        let mut options = RenderTargetOptions::default();
        options.texture_type = TextureType::HalfFloat;
        options.depth_buffer = false;
        let probe = RenderTarget::new_with_options(SIZE, SIZE, options)
            .expect("HalfFloatType is a colour type");
        let mut material = MeshBasicNodeMaterial::new();
        material.fragment_node = Some(texture_uv(&self.velocity, uv()));
        material.depth_test = false;
        material.depth_write = false;
        self.renderer.set_render_target(Some(probe.clone()));
        self.renderer.render_quad(&QuadMesh::new(material));
        self.renderer.set_render_target(None);
        self.renderer
            .render_quad(&QuadMesh::new(MeshBasicNodeMaterial::new()));

        let pixels = self
            .renderer
            .read_target_pixels_rgba16f(&probe)
            .expect("the probe is rgba16float")
            .2;
        let i = (((SIZE / 2) * SIZE + SIZE / 2) * 4) as usize;
        ([pixels[i], pixels[i + 1]], writes)
    }
}

fn plane() -> std::rc::Rc<three_rs::core::BufferGeometry> {
    Rc::new(plane_geometry(20.0, 20.0, 1, 1))
}

fn assert_near(actual: [f32; 2], expected: [f32; 2], what: &str) {
    // Half-float storage: ten mantissa bits.
    let close = |a: f32, b: f32| (a - b).abs() <= 1e-3 * b.abs().max(1.0);
    assert!(
        close(actual[0], expected[0]) && close(actual[1], expected[1]),
        "{what}: velocity {actual:?}, expected {expected:?}"
    );
}

#[test]
fn velocity_follows_the_motion() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);

    let renderer = an_object_that_moves(Rig::new(renderer, Scene::new()));
    let renderer = a_skinned_mesh_whose_bone_moves(renderer);
    let renderer = an_instance_that_moves(renderer);
    let renderer = a_batch_that_moves(renderer);
    let renderer = partial_instance_upload(renderer);
    let renderer = instances_placed_by_storage(renderer);
    let renderer = instances_placed_by_a_node(renderer);
    a_projection_override_hides_the_jitter(renderer);
}

/// The model matrix's history: zero, then the one-unit move, then zero.
fn an_object_that_moves(mut rig: Rig) -> Renderer {
    let mesh = Mesh::new(plane(), MeshBasicNodeMaterial::new());
    rig.scene.add(&mesh);

    assert_near(rig.frame(), [0.0, 0.0], "the first frame");

    mesh.borrow_mut().position.x = 1.0;
    assert_near(rig.frame(), [ONE_UNIT_NDC, 0.0], "the frame after the move");

    assert_near(rig.frame(), [0.0, 0.0], "the frame after that");

    // The camera's history: the camera moving up one unit is the scene
    // moving down one.
    rig.camera.node.borrow_mut().position.y = 1.0;
    assert_near(
        rig.frame(),
        [0.0, -ONE_UNIT_NDC],
        "the frame after the camera moves",
    );
    assert_near(rig.frame(), [0.0, 0.0], "the camera at rest");
    rig.renderer
}

/// `positionPrevious` skinned with last frame's bones: the mesh never moves,
/// its one bone does.
fn a_skinned_mesh_whose_bone_moves(renderer: Renderer) -> Renderer {
    let mut geometry = plane_geometry(20.0, 20.0, 1, 1);
    let count = geometry.position().unwrap().count();
    geometry.set_attribute("skinIndex", BufferAttribute::new(vec![0.0; count * 4], 4));
    geometry.set_attribute(
        "skinWeight",
        BufferAttribute::new([1.0, 0.0, 0.0, 0.0].repeat(count), 4),
    );
    let mesh = SkinnedMesh::new(Rc::new(geometry), MeshBasicNodeMaterial::new());
    let bone = Bone::new();
    mesh.add(&bone);
    let skeleton = Rc::new(RefCell::new(Skeleton::new(vec![bone.clone()], None)));
    SkinnedMesh::bind(&mesh, skeleton, None);

    let scene = Scene::new();
    scene.add(&mesh);
    let mut rig = Rig::new(renderer, scene);

    assert_near(rig.frame(), [0.0, 0.0], "the skinned mesh's first frame");

    bone.borrow_mut().position.x = 1.0;
    assert_near(
        rig.frame(),
        [ONE_UNIT_NDC, 0.0],
        "the frame after the bone moves",
    );

    assert_near(rig.frame(), [0.0, 0.0], "the bone at rest");
    rig.renderer
}

fn a_batch_that_moves(renderer: Renderer) -> Renderer {
    let mesh = BatchedMesh::new(1, 4, 6, MeshBasicNodeMaterial::new());
    let instance = {
        let mut object = mesh.borrow_mut();
        let batch = object.payload.batched_mesh_mut().unwrap();
        let geometry = batch.add_geometry(&plane());
        batch.add_instance(geometry)
    };
    let scene = Scene::new();
    scene.add(&mesh);
    let mut rig = Rig::new(renderer, scene);
    let move_to = |x| {
        let mut matrix = Matrix4::identity();
        matrix.make_translation(x, 0.0, 0.0);
        mesh.borrow_mut()
            .payload
            .batched_mesh_mut()
            .unwrap()
            .set_matrix_at(instance, &matrix);
    };
    move_to(1.0);
    assert_near(
        rig.frame(),
        [0.0, 0.0],
        "batch seeded at its initial position",
    );
    move_to(2.0);
    assert_near(rig.frame(), [ONE_UNIT_NDC, 0.0], "batch moved");
    assert_near(rig.frame(), [0.0, 0.0], "batch at rest");
    assert_near(rig.frame(), [0.0, 0.0], "batch still at rest");
    rig.renderer
}

/// `positionPrevious` placed by last frame's `instanceMatrix`: the mesh never
/// moves, its one instance does.
fn an_instance_that_moves(renderer: Renderer) -> Renderer {
    let mesh = InstancedMesh::new(plane(), MeshBasicNodeMaterial::new(), 1);
    let scene = Scene::new();
    scene.add(&mesh);
    let mut rig = Rig::new(renderer, scene);
    assert_near(rig.frame(), [0.0, 0.0], "the instance's first frame");

    let mut matrix = Matrix4::identity();
    matrix.make_translation(1.0, 0.0, 0.0);
    mesh.borrow_mut()
        .payload
        .instanced_mesh_mut()
        .unwrap()
        .set_matrix_at(0, &matrix);
    assert_near(
        rig.frame(),
        [ONE_UNIT_NDC, 0.0],
        "the frame after the instance moves",
    );
    assert_near(rig.frame(), [0.0, 0.0], "the instance at rest");
    rig.renderer
}

/// Only the second plane covers the probe. Its CPU edit stays out of the upload.
fn partial_instance_upload(renderer: Renderer) -> Renderer {
    let mesh = InstancedMesh::new(plane(), MeshBasicNodeMaterial::new(), 2);
    let scene = Scene::new();
    scene.add(&mesh);
    let mut rig = Rig::new(renderer, scene);
    let move_plane = |index, x| {
        let mut matrix = Matrix4::identity();
        matrix.make_translation(x, 0.0, 0.0);
        mesh.borrow_mut()
            .payload
            .instanced_mesh_mut()
            .unwrap()
            .set_matrix_at(index, &matrix);
    };
    let outside_view = 30.0;
    move_plane(0, outside_view);
    assert_near(rig.frame(), [0.0, 0.0], "before partial upload");
    move_plane(0, outside_view + 1.0);
    move_plane(1, 1.0);
    mesh.borrow()
        .payload
        .instanced_mesh()
        .unwrap()
        .instance_matrix
        .add_update_range(0, Matrix4::identity().elements.len());
    assert_near(rig.frame(), [0.0, 0.0], "only the offscreen plane moved");
    assert_near(
        rig.frame(),
        [0.0, 0.0],
        "unuploaded edit stays out of history",
    );
    rig.renderer
}

/// The same through `instance( matrices )`, in a uniform buffer and, past its
/// limit, in vertex attributes.
fn instances_placed_by_a_node(mut renderer: Renderer) -> Renderer {
    /// 64-byte matrices past `maxUniformBufferBindingSize`.
    const MANY: usize = 1100;
    // A second declaration after growth uses vertex attributes. Exercise both draw orders.
    for (count, shared_order) in [(1, None), (MANY, None), (1, Some(1.0)), (1, Some(-1.0))] {
        let identity = Matrix4::identity().elements.map(|e| e as f32);
        let matrices = Rc::new(RefCell::new(InstancedBufferAttribute::new(
            identity.repeat(count),
            16,
        )));
        let placed_mesh = || {
            let mut material = MeshBasicNodeMaterial::new();
            material.position_node = Some(block(
                vec![instance(matrices.clone(), None)],
                position_local(),
            ));
            let mesh = Mesh::new(plane(), material);
            mesh.borrow_mut().mesh_mut().unwrap().count = Some(count);
            mesh
        };
        let mesh = placed_mesh();
        let scene = Scene::new();
        scene.add(&mesh);
        let mut rig = Rig::new(renderer, scene);
        if count == 1 {
            // Build the uniform layout before requesting velocity. Only the backing grows.
            rig.renderer.render(&rig.scene, &mut rig.camera);
            *matrices.borrow_mut() =
                InstancedBufferAttribute::new(identity.repeat(MANY), identity.len());
        }
        if let Some(order) = shared_order {
            let behind = placed_mesh();
            behind.borrow_mut().position.z = -1.0;
            behind.borrow_mut().render_order = order;
            rig.scene.add(&behind);
        }
        assert_near(rig.frame(), [0.0, 0.0], "instance()'s first frame");
        if count == 1 {
            // Edit matrix zero but upload only the second matrix.
            matrices.borrow_mut().array_mut()[12] = 1.0;
            matrices
                .borrow()
                .add_update_range(identity.len(), identity.len());
            assert_near(rig.frame(), [0.0, 0.0], "pending motion");
            assert_near(
                rig.frame(),
                [0.0, 0.0],
                "pending motion stays out of history",
            );
        }

        for matrix in matrices.borrow_mut().array_mut().chunks_mut(16) {
            matrix[12] = 1.0;
        }
        assert_near(
            rig.frame(),
            [ONE_UNIT_NDC, 0.0],
            "the frame after instance()'s matrices move",
        );
        assert_near(rig.frame(), [0.0, 0.0], "instance() at rest");
        renderer = rig.renderer;
    }
    renderer
}

/// `velocity.setProjectionMatrix( m )`: with the override held at the
/// original projection, a changed camera projection (TRAA's jitter) does not
/// read as motion.
fn a_projection_override_hides_the_jitter(renderer: Renderer) {
    let scene = Scene::new();
    scene.add(&Mesh::new(plane(), MeshBasicNodeMaterial::new()));
    let mut rig = Rig::new(renderer, scene);

    let original = rig.camera.projection_matrix();
    rig.renderer.set_velocity_projection_matrix(Some(original));
    assert_near(rig.frame(), [0.0, 0.0], "the first frame");

    rig.camera
        .set_view_offset(SIZE as f64, SIZE as f64, 0.5, 0.5, SIZE as f64, SIZE as f64);
    assert_near(
        rig.frame(),
        [0.0, 0.0],
        "a jittered frame under the override",
    );

    // Without the override the same jitter is a velocity: last frame's
    // projection is the override, this frame's the jittered one.
    rig.renderer.set_velocity_projection_matrix(None);
    assert_ne!(rig.frame(), [0.0, 0.0], "the jitter, seen");
}

fn instances_placed_by_storage(renderer: Renderer) -> Renderer {
    use three_rs::core::{ArrayKind, StorageBufferAttribute, TypedArray};
    let identity = Matrix4::identity().elements.map(|e| e as f32);
    let matrices = StorageBufferAttribute::new_instanced(
        TypedArray::F32(identity.to_vec()),
        identity.len(),
        ArrayKind::F32,
    );
    let mut material = MeshBasicNodeMaterial::new();
    material.position_node = Some(block(
        vec![instance(matrices.clone(), None)],
        position_local(),
    ));
    let mesh = Mesh::new(plane(), material);
    mesh.borrow_mut().mesh_mut().unwrap().count = Some(1);
    let scene = Scene::new();
    scene.add(&mesh);
    let mut rig = Rig::new(renderer, scene);
    assert_near(rig.frame(), [0.0, 0.0], "storage first frame");
    // The draw still declares one instance after the CPU backing grows.
    matrices.array_mut().extend_from_slice(&identity);
    for (x, direction) in [(1.0, 1.0), (0.0, -1.0)] {
        matrices.array_mut()[12] = x;
        matrices.set_needs_update();
        let (velocity, writes) = rig.frame_with_writes();
        assert_near(velocity, [direction * ONE_UNIT_NDC, 0.0], "storage motion");
        assert_eq!(writes, 1, "only the current storage pose changed");
        assert_near(rig.frame(), [0.0, 0.0], "storage at rest");
        // The previous pose has now caught up with the current pose.
        let (velocity, writes) = rig.frame_with_writes();
        assert_near(velocity, [0.0, 0.0], "steady storage");
        assert_eq!(writes, 0, "steady storage matrices were re-uploaded");
    }
    rig.renderer
}
