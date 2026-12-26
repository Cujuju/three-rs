//! `Material.polygonOffset`, `.polygonOffsetFactor` and `.polygonOffsetUnits`:
//! depth bias reaches the pipeline, keys the pipeline cache, and is ignored on
//! non-triangle topologies (as WebGPU and `WebGPUPipelineUtils` require).

use std::rc::Rc;

use three_rs::core::BufferGeometry;
use three_rs::geometries::plane_geometry;
use three_rs::materials::DepthFunc;
use three_rs::{
    Color, Line, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer, RendererParameters,
    Scene, Vector3,
};

const W: u32 = 32;
const H: u32 = 32;

fn center_rgb(pixels: &[u8]) -> [u8; 3] {
    let i = ((H as usize / 2) * W as usize + W as usize / 2) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

#[test]
fn polygon_offset_biases_triangles_keys_pipelines_and_skips_lines() {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 5.0;
    camera.update_matrix_world();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);

    let quad = Rc::new(plane_geometry(2.0, 2.0, 1, 1));
    let mut back_mat = MeshBasicNodeMaterial::new();
    back_mat.color = Color::new(1.0, 0.0, 0.0);
    let back = Mesh::new(quad.clone(), back_mat);
    back.borrow_mut().render_order = 0.0;

    let mut front_mat = MeshBasicNodeMaterial::new();
    front_mat.color = Color::new(0.0, 1.0, 0.0);
    // Strict `<`: two coplanar quads at z = 0 fail the depth test unless the
    // first one was pushed deeper by `polygon_offset`.
    front_mat.depth_func = DepthFunc::Less;
    let front = Mesh::new(quad, front_mat);
    front.borrow_mut().render_order = 1.0;

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    scene.add(&back);
    scene.add(&front);

    // Without polygon offset, equal depth fails `DepthFunc::Less` -> red wins.
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(center_rgb(&pixels), [255, 0, 0]);

    // Enabling `polygon_offset` on the existing material (no `set_needs_update`)
    // must hit a new pipeline and push the red quad back -> green wins.
    {
        let mut obj = back.borrow_mut();
        let mat = obj.payload.material_mut().unwrap();
        mat.polygon_offset = true;
        mat.polygon_offset_factor = 1.0;
        mat.polygon_offset_units = 2.0;
    }
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(center_rgb(&pixels), [0, 255, 0]);

    // Reversing the bias (negative units pulls the red quad closer) must pick a
    // distinct pipeline and let red win again.
    {
        let mut obj = back.borrow_mut();
        let mat = obj.payload.material_mut().unwrap();
        mat.polygon_offset_units = -2.0;
    }
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(center_rgb(&pixels), [255, 0, 0]);

    // Disabling `polygon_offset` must ignore non-zero units/factor and return
    // to the unbiased pipeline -> red wins.
    {
        let mut obj = back.borrow_mut();
        let mat = obj.payload.material_mut().unwrap();
        mat.polygon_offset = false;
        mat.polygon_offset_units = 2.0;
    }
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(center_rgb(&pixels), [255, 0, 0]);

    // Tilt both coplanar quads so the depth slope is non-zero, then exercise
    // `polygon_offset_factor` (`depthBiasSlopeScale`) alone with zero units.
    back.borrow_mut().set_rotation(0.0, 0.5, 0.0);
    front.borrow_mut().set_rotation(0.0, 0.5, 0.0);
    {
        let mut obj = back.borrow_mut();
        let mat = obj.payload.material_mut().unwrap();
        mat.polygon_offset = true;
        mat.polygon_offset_factor = 2.0;
        mat.polygon_offset_units = 0.0;
    }
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(center_rgb(&pixels), [0, 255, 0]);

    // Negative slope scale pulls the red quad closer -> distinct pipeline, red wins.
    {
        let mut obj = back.borrow_mut();
        let mat = obj.payload.material_mut().unwrap();
        mat.polygon_offset_factor = -2.0;
    }
    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(center_rgb(&pixels), [255, 0, 0]);

    // Non-triangle topologies (`Line` = `LineStrip`) must ignore `polygon_offset`
    // rather than triggering a WebGPU validation error. Pin y to row `H / 2`'s
    // centre so the hairline hits `center_rgb` deterministically.
    let y = -1.0 / f64::from(H);
    let mut line_geom = BufferGeometry::new();
    line_geom.set_from_points(&[Vector3::new(-1.0, y, 0.5), Vector3::new(1.0, y, 0.5)]);
    let mut line_mat = MeshBasicNodeMaterial::line(Color::new(0.0, 0.0, 1.0));
    line_mat.polygon_offset = true;
    line_mat.polygon_offset_factor = 1.0;
    line_mat.polygon_offset_units = 2.0;
    let line = Line::new(Rc::new(line_geom), line_mat);
    scene.add(&line);

    renderer.render(&scene, &mut camera);
    let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(center_rgb(&pixels), [0, 0, 255]);
}
