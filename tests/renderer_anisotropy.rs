//! An anisotropic material's highlight under a direct light is stretched along
//! the tangent.

use std::rc::Rc;

use three_rs::{
    sphere_geometry, Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, OrthographicCamera,
    Renderer, RendererParameters, Scene,
};

const SIZE: u32 = 64;

/// How many columns and rows the highlight of a black sphere lit from the
/// camera reaches, at `anisotropy` and `rotation`.
fn highlight(renderer: &mut Renderer, anisotropy: f64, rotation: f64) -> (usize, usize) {
    let mut material = MeshBasicNodeMaterial::physical(Color::from_hex(0x000000), 0.3, 0.0);
    material.anisotropy = anisotropy;
    material.anisotropy_rotation = rotation;
    let scene = Scene::new();
    scene.add(&Mesh::new(Rc::new(sphere_geometry(1.0, 64, 32)), material));
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
    light.borrow_mut().position.set(0.0, 0.0, 1.0);
    scene.add(&light);

    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 20.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();
    renderer.render(&scene, &mut camera);
    let (width, height, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    let (width, height) = (width as usize, height as usize);
    let lit = |x: usize, y: usize| pixels[(y * width + x) * 4] > 60;
    (
        (0..width).filter(|&x| lit(x, height / 2)).count(),
        (0..height).filter(|&y| lit(width / 2, y)).count(),
    )
}

#[test]
fn the_highlight_follows_the_anisotropy() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));

    let (wide, high) = highlight(&mut renderer, 0.0, 0.0);
    assert!(wide > 4 && wide.abs_diff(high) <= 1, "round: {wide} {high}");
    // The sphere's tangent runs along u, left to right.
    let (wide, high) = highlight(&mut renderer, 0.8, 0.0);
    assert!(wide > high * 3 / 2, "wide: {wide} {high}");
    let (wide, high) = highlight(&mut renderer, 0.8, std::f64::consts::FRAC_PI_2);
    assert!(high > wide * 3 / 2, "high: {wide} {high}");
}
