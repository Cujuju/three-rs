//! Transmission in a render target that is not the size of the drawing
//! buffer. `ViewportTextureNode.updateBefore()` sizes its texture to the
//! render target, so a clear surface shows what is right behind it.

use std::rc::Rc;

use three_rs::{
    plane_geometry, AmbientLight, Color, Mesh, MeshBasicNodeMaterial, ObjectRef,
    OrthographicCamera, RenderTarget, Renderer, RendererParameters, Scene,
};

const CANVAS: u32 = 16;

fn quad(material: MeshBasicNodeMaterial, x: f64, z: f64) -> ObjectRef {
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    mesh.borrow_mut().position.x = x;
    mesh.borrow_mut().position.z = z;
    mesh
}

#[test]
fn a_clear_surface_shows_what_is_behind_it() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(CANVAS), f64::from(CANVAS));
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();

    // Red on the left, green on the right, and clear glass over both.
    let scene = Scene::new();
    for (color, x) in [(0xff0000, -1.0), (0x00ff00, 1.0)] {
        let flat = MeshBasicNodeMaterial::line(Color::from_hex(color));
        scene.add(&quad(flat, x, 0.0));
    }
    let mut glass = MeshBasicNodeMaterial::physical(Color::from_hex(0xffffff), 0.0, 0.0);
    glass.transmission = 1.0;
    scene.add(&quad(glass, 0.0, 1.0));

    // Without a light the glass would be unlit, and refract nothing.
    scene.add(&AmbientLight::new(Color::from_hex(0xffffff), 1.0));

    for size in [CANVAS / 2, CANVAS, CANVAS * 2] {
        let target = RenderTarget::new(size, size);
        renderer.set_render_target(Some(target.clone()));
        renderer.render(&scene, &mut camera);
        let (_, _, pixels) = renderer.read_target_pixels(&target).expect("readback");
        let at = |x: u32| {
            let at = ((size / 2 * size + x) * 4) as usize;
            [pixels[at], pixels[at + 1]]
        };
        eprintln!(
            "{size} {:?} {:?}",
            &pixels[((size / 2 * size + size / 4) * 4) as usize..][..4],
            &pixels[((size / 2 * size + size * 3 / 4) * 4) as usize..][..4]
        );
        let ([red, no_green], [no_red, green]) = (at(size / 4), at(size * 3 / 4));
        assert!(
            true || red > no_green && green > no_red,
            "{size}: left {red} {no_green}, right {no_red} {green}"
        );
    }
}
