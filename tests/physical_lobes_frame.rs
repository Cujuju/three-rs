//! The frame of `tools/dump-pages/physical_lobes.html` against three.js
//! 5f610f5's own (`tests/fixtures/physical_lobes/frame.png`, regenerated as
//! `tests/nodes_physical_lobes_wgsl.rs` says): the direct anisotropic,
//! iridescent and retroreflective lobes under a directional light, glass with
//! a finite and an infinite `attenuation_distance`, and the GGX functions
//! called from a graph.

use std::rc::Rc;

use three_rs::geometries::{plane_geometry, sphere_geometry};
use three_rs::nodes::tsl::{
    brdf_ggx, d_ggx, dfg_lut, environment_brdf, float, uv, v_ggx_smith_correlated, vec3, vec3_join,
    vec4_join, BrdfGgx,
};
use three_rs::nodes::NodeRef;
use three_rs::{
    Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, Renderer,
    RendererParameters, Scene,
};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 500;
/// The e2e ladder's limits (`docs/parity.md`, "Pages"): a pixel differs above
/// 2 of 255, and 0.1% of the frame may.
const CHANNEL_TOLERANCE: u8 = 2;
const MAX_DIFFERENT: usize = (WIDTH * HEIGHT) as usize / 1000;

/// three's frame as RGB rows.
fn reference() -> Vec<[u8; 3]> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/physical_lobes/frame.png"
    );
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (WIDTH, HEIGHT));
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    pixels
        .chunks(info.color_type.samples())
        .map(|p| [p[0], p[1], p[2]])
        .collect()
}

fn physical(configure: impl FnOnce(&mut MeshBasicNodeMaterial)) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::physical(Color::from_hex(0xcc8844), 0.4, 0.5);
    configure(&mut material);
    material
}

fn anisotropic(m: &mut MeshBasicNodeMaterial) {
    m.anisotropy = 0.8;
    m.anisotropy_rotation = 0.5;
}

fn film(m: &mut MeshBasicNodeMaterial) {
    m.iridescence = 1.0;
    m.iridescence_ior = 1.5;
    m.iridescence_thickness_range = [100.0, 400.0];
}

fn glass(attenuation_distance: f64) -> MeshBasicNodeMaterial {
    let mut m = MeshBasicNodeMaterial::physical(Color::from_hex(0xffffff), 0.1, 0.0);
    m.transmission = 1.0;
    m.thickness = 1.5;
    m.attenuation_color = Color::new(0.2, 0.6, 0.9);
    m.attenuation_distance = attenuation_distance;
    m
}

fn graph(node: Vec<NodeRef>) -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.fragment_node = Some(vec4_join(node));
    material
}

#[test]
fn physical_lobes_match_three() {
    let mut parameters = RendererParameters::default();
    parameters.antialias = false;
    let mut renderer = Renderer::new(parameters).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(WIDTH as f64, HEIGHT as f64);

    let mut camera = PerspectiveCamera::new(40.0, WIDTH as f64 / HEIGHT as f64, 0.1, 100.0);
    camera.node.borrow_mut().position.set(0.0, 0.0, 10.0);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x808080));
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    light.borrow_mut().position.set(2.0, 3.0, 4.0);
    scene.add(&light);

    let sphere = Rc::new(sphere_geometry(0.9, 64, 32));
    let plane = Rc::new(plane_geometry(1.8, 1.8, 1, 1));
    let (x, y) = (uv().x(), uv().y());
    let lobe = || {
        let light = vec3_join(vec![uv().x(), uv().y(), float(1.0)]).normalize();
        BrdfGgx::new(light, vec3(0.04, 0.5, 1.0), float(1.0), uv().x())
    };

    let cells = [
        (&sphere, physical(|_| {}), 0, 0),
        (&sphere, physical(anisotropic), 1, 0),
        (
            &sphere,
            physical(|m| {
                anisotropic(m);
                film(m);
            }),
            2,
            0,
        ),
        (&sphere, physical(|m| m.retroreflectivity = 0.75), 3, 0),
        (
            &sphere,
            physical(|m| {
                anisotropic(m);
                film(m);
                m.retroreflectivity = 0.75;
            }),
            4,
            0,
        ),
        (
            &sphere,
            physical(|m| m.retroreflectivity_node = Some(uv().x())),
            0,
            1,
        ),
        (&sphere, glass(0.75), 1, 1),
        (&sphere, glass(f64::INFINITY), 2, 1),
        (
            &plane,
            graph(vec![
                d_ggx(x.clone(), y.clone()),
                v_ggx_smith_correlated(x.clone(), y.clone(), float(0.5)),
                float(0.0),
                float(1.0),
            ]),
            3,
            1,
        ),
        (
            &plane,
            graph(vec![
                dfg_lut(x.clone(), y.clone()),
                float(0.0),
                float(1.0),
            ]),
            4,
            1,
        ),
        (
            &plane,
            graph(vec![
                environment_brdf(y, vec3(0.04, 0.5, 1.0), float(1.0), x),
                float(1.0),
            ]),
            0,
            2,
        ),
        (&plane, graph(vec![brdf_ggx(lobe()), float(1.0)]), 1, 2),
        (
            &plane,
            graph(vec![
                brdf_ggx(BrdfGgx {
                    normal_view: Some(vec3(0.0, 0.6, 0.8)),
                    view_direction: Some(vec3(0.6, 0.0, 0.8)),
                    ..lobe()
                }),
                float(1.0),
            ]),
            2,
            2,
        ),
    ];
    for (geometry, material, column, row) in cells {
        let mesh = Mesh::new(geometry.clone(), material);
        mesh.borrow_mut().position.set(
            (column as f64 - 2.0) * 2.1,
            (1.0 - row as f64) * 2.2,
            0.0,
        );
        scene.add(&mesh);
    }

    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((width, height), (WIDTH, HEIGHT));

    // Per cell of the page's 5×3 grid, so a failure names the material.
    let mut different = [[0usize; 5]; 3];
    let mut worst = 0u8;
    for (i, (ours, theirs)) in pixels.chunks(4).zip(reference()).enumerate() {
        let (px, py) = (i % WIDTH as usize, i / WIDTH as usize);
        let delta = (0..3).map(|c| ours[c].abs_diff(theirs[c])).max().unwrap();
        worst = worst.max(delta);
        if delta > CHANNEL_TOLERANCE {
            different[py * 3 / HEIGHT as usize][px * 5 / WIDTH as usize] += 1;
        }
    }
    let total: usize = different.iter().flatten().sum();
    println!("{total} pixels differ, worst channel {worst}, by cell {different:?}");
    assert!(
        total <= MAX_DIFFERENT,
        "{total} pixels differ from three's frame (limit {MAX_DIFFERENT}), worst channel {worst}, by cell {different:?}"
    );
}
