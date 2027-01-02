//! The camera, view-frame and batch accessors and the compute ids on a real
//! device. The WGSL is gated by
//! `tests/nodes_tsl_accessors.rs`; this checks what reaches the buffers.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::rc::Rc;

use three_rs::cameras::RenderCamera;
use three_rs::core::ObjectRef;
use three_rs::geometries::plane_geometry;
use three_rs::materials::MeshBasicNodeMaterial;
use three_rs::math::{Matrix4, Vector4};
use three_rs::nodes::tsl::*;
use three_rs::nodes::{ComputeFlow, NodeRef, Type};
use three_rs::objects::BatchedMesh;
use three_rs::{
    ArrayCamera, Color, Mesh, OrthographicCamera, PerspectiveCamera, Renderer, RendererParameters,
    Scene, Vector3,
};

const SIZE: u32 = 64;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const YELLOW: [u8; 3] = [255, 255, 0];

#[test]
fn accessors_reach_the_device() {
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);

    view_frames_follow_the_uvs(&mut renderer);
    batch_indirect_index_is_the_instance(&mut renderer);
    camera_accessors_tell_views_apart(&mut renderer);
    compute_ids_count_the_grid(&mut renderer);
    storage_barrier_orders_a_workgroup(&mut renderer);
    ggx_terms_match_their_formulas(&mut renderer);
    bitcast_keeps_the_bits(&mut renderer);
}

fn draw(renderer: &mut Renderer, objects: &[&ObjectRef], camera: &mut dyn RenderCamera) -> Vec<u8> {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    for object in objects {
        object.borrow_mut().frustum_culled = false;
        scene.add(object);
    }
    renderer.render(&scene, camera);
    renderer.read_canvas_pixels().unwrap().2
}

/// The `[ -1, 1 ]` square, `y` up.
fn square() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera
}

/// The pixel at `x`, `y` in `[ 0, 1 )` from the top left.
fn at(pixels: &[u8], x: f64, y: f64) -> [u8; 3] {
    let texel = |v: f64| (v * SIZE as f64) as usize;
    let i = (texel(y) * SIZE as usize + texel(x)) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn shaded(node: NodeRef) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(node);
    material
}

fn full_quad(node: NodeRef) -> ObjectRef {
    Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), shaded(node))
}

/// On a plane `u` runs along its x and `v` along its y, whichever way it is
/// turned: the frame is the screen's, not the attribute's.
fn view_frames_follow_the_uvs(renderer: &mut Renderer) {
    let (t, b) = (tangent_view_frame(), bitangent_view_frame());
    let upright = join(Type::Vec3, vec![t.x(), b.y(), abs(t.y())]);
    let turned = join(Type::Vec3, vec![t.y(), b.x().mul(-1.0), abs(t.x())]);
    for (color, turn) in [(upright, 0.0), (turned, std::f64::consts::FRAC_PI_2)] {
        let mesh = full_quad(color);
        mesh.borrow_mut().set_rotation(0.0, 0.0, turn);
        let pixels = draw(renderer, &[&mesh], &mut square());
        assert_eq!(at(&pixels, 0.5, 0.5), YELLOW, "turned by {turn}");
    }
}

/// Instance 0 is the farther one, so the front-to-back sort draws it second
/// and a draw index would swap the colours.
fn batch_indirect_index_is_the_instance(renderer: &mut Renderer) {
    let index = batch_indirect_index().to(Type::F32);
    let color = join(
        Type::Vec3,
        vec![index.clone(), float(1.0).sub(index), float(0.0)],
    );
    let mesh = BatchedMesh::new(2, 16, 24, shaded(color));
    {
        let mut object = mesh.borrow_mut();
        let batch = object.payload.batched_mesh_mut().unwrap();
        let quad = batch.add_geometry(&plane_geometry(0.8, 0.8, 1, 1));
        for (x, z) in [(-0.5, -1.0), (0.5, 1.0)] {
            let instance = batch.add_instance(quad);
            let mut matrix = Matrix4::identity();
            matrix.make_translation(x, 0.0, z);
            batch.set_matrix_at(instance, &matrix);
        }
    }
    let pixels = draw(renderer, &[&mesh], &mut square());
    assert_eq!(at(&pixels, 0.25, 0.5), GREEN, "instance 0");
    assert_eq!(at(&pixels, 0.75, 0.5), RED, "instance 1");
}

fn camera_accessors_tell_views_apart(renderer: &mut Renderer) {
    let half = SIZE as f64 / 2.0;
    let viewport = camera_viewport();
    let color = join(
        Type::Vec3,
        vec![
            camera_index().to(Type::F32),
            viewport.x().div(half),
            viewport.z().div(half).sub(viewport.w().div(half * 2.0)),
        ],
    );
    let mesh = Mesh::new(Rc::new(plane_geometry(50.0, 50.0, 1, 1)), shaded(color));

    // Two views side by side: `( 0, 0, half, SIZE )`, `( half, 0, half, SIZE )`.
    let views = [0.0, half].map(|x| {
        let mut camera = PerspectiveCamera::new(50.0, 0.5, 0.1, 100.0);
        camera.viewport = Some(Vector4::new(x, 0.0, half, SIZE as f64));
        camera.node.borrow_mut().position.z = 5.0;
        camera.look_at(&Vector3::ZERO);
        camera.update_matrix_world();
        camera
    });
    let mut array = ArrayCamera::new(views.to_vec());
    array.node.borrow_mut().position.z = 5.0;
    let pixels = draw(renderer, &[&mesh], &mut array);
    assert_eq!(at(&pixels, 0.25, 0.5), [0, 0, 0], "view 0");
    assert_eq!(at(&pixels, 0.75, 0.5), YELLOW, "view 1");

    // An ordinary camera is view 0, over the whole drawing buffer.
    let pixels = draw(renderer, &[&mesh], &mut square());
    assert_eq!(at(&pixels, 0.5, 0.5), BLUE);
}

fn compute_ids_count_the_grid(renderer: &mut Renderer) {
    const COUNT: u32 = 256;
    const GROUP: [u32; 2] = [8, 4];
    /// Packs `x` and `y` into one word.
    const ROW: u32 = 1000;
    let packed = |id: NodeRef| id.y().mul(uint(ROW)).add(id.x());
    let global = instanced_array(COUNT as usize, Type::U32);
    let local = instanced_array(COUNT as usize, Type::U32);
    let mut flow = ComputeFlow::new(
        vec![
            global.element(instance_index()).assign(packed(global_id())),
            local.element(instance_index()).assign(packed(local_id())),
        ],
        COUNT as usize,
    );
    flow.workgroup_size = [GROUP[0], GROUP[1], 1];
    renderer.compute(&flow).unwrap();

    let width = COUNT / GROUP[1];
    let expected = |cell: fn(u32, u32) -> (u32, u32)| -> Vec<u32> {
        (0..COUNT)
            .map(|i| cell(i % width, i / width))
            .map(|(x, y)| y * ROW + x)
            .collect()
    };
    assert_eq!(
        renderer.read_storage_buffer_u32(&global).unwrap(),
        expected(|x, y| (x, y)),
        "globalId"
    );
    assert_eq!(
        renderer.read_storage_buffer_u32(&local).unwrap(),
        expected(|x, y| (x % GROUP[0], y % GROUP[1])),
        "localId"
    );
}

/// Each invocation reads what its neighbour stored before the barrier.
fn storage_barrier_orders_a_workgroup(renderer: &mut Renderer) {
    const COUNT: usize = 128;
    let stored = instanced_array(COUNT, Type::U32);
    let read = instanced_array(COUNT, Type::U32);
    let index = instance_index();
    let flow = ComputeFlow::new(
        vec![
            stored.element(index.clone()).assign(index.mul(uint(3))),
            storage_barrier(),
            read.element(index.clone())
                .assign(stored.element(index.bit_xor(uint(1)))),
        ],
        COUNT,
    );
    renderer.compute(&flow).unwrap();
    let expected: Vec<u32> = (0..COUNT as u32).map(|i| (i ^ 1) * 3).collect();
    assert_eq!(renderer.read_storage_buffer_u32(&read).unwrap(), expected);
}

/// The terms at one point, against `functions/BSDF/` written out in Rust and
/// the first texel of three's DFG table.
fn ggx_terms_match_their_formulas(renderer: &mut Renderer) {
    const ALPHA: f32 = 0.25;
    const DOT_NH: f32 = 0.9;
    const DOT_NL: f32 = 0.6;
    const DOT_NV: f32 = 0.7;
    /// `0x30b5` and `0x3ad1` as half floats.
    const FIRST_TEXEL: [f32; 2] = [0.147_094_73, 0.852_050_8];
    /// The centre of that texel in the 16x16 table.
    const TEXEL_CENTRE: f64 = 0.5 / 16.0;
    const F0: f32 = 0.04;

    let value = |v: f32| float(v as f64);
    let centre = || float(TEXEL_CENTRE);
    let f0 = || vec3(F0 as f64, F0 as f64, F0 as f64);
    let dfg = dfg_lut(centre(), centre());
    let terms = [
        d_ggx(value(ALPHA), value(DOT_NH)),
        v_ggx_smith_correlated(value(ALPHA), value(DOT_NL), value(DOT_NV)),
        dfg.x(),
        dfg.y(),
        environment_brdf(centre(), f0(), float(1.0), centre()).x(),
        environment_brdf_multi_scattering(f0(), float(1.0), dfg.clone()).x(),
    ];
    let out = instanced_array(terms.len(), Type::F32);
    let statements = terms
        .iter()
        .enumerate()
        .map(|(i, term)| out.element(uint(i as u32)).assign(term.clone()))
        .collect();
    renderer.compute(&ComputeFlow::new(statements, 1)).unwrap();

    let a2 = ALPHA * ALPHA;
    let denom = 1.0 - DOT_NH * DOT_NH * (1.0 - a2);
    let lambda = |l: f32, v: f32| l * (a2 + (1.0 - a2) * v * v).sqrt();
    let [scale, bias] = FIRST_TEXEL;
    let single = F0 * scale + bias;
    let missing = 1.0 - (scale + bias);
    let average = F0 + (1.0 - F0) * 0.047619;
    let expected = [
        a2 / (denom * denom) * std::f32::consts::FRAC_1_PI,
        0.5 / (lambda(DOT_NL, DOT_NV) + lambda(DOT_NV, DOT_NL)),
        scale,
        bias,
        single,
        single + single * average / (1.0 - missing * average) * missing,
    ];
    let read = renderer.read_storage_buffer(&out).unwrap();
    for (i, (ours, wanted)) in read.iter().zip(expected).enumerate() {
        assert!(
            (ours - wanted).abs() < 1e-4,
            "term {i}: {ours}, not {wanted}"
        );
    }
}

fn bitcast_keeps_the_bits(renderer: &mut Renderer) {
    const VALUE: f32 = -1.5;
    let out = instanced_array(1, Type::U32);
    let flow = ComputeFlow::new(
        vec![out
            .element(instance_index())
            .assign(bitcast(float(VALUE as f64), Type::U32))],
        1,
    );
    renderer.compute(&flow).unwrap();
    assert_eq!(
        renderer.read_storage_buffer_u32(&out).unwrap(),
        [VALUE.to_bits()]
    );
}
