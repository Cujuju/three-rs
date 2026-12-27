//! `scene.overrideMaterial` and what `Renderer.renderObject()` gives it of each
//! object's own material before it draws with it: the `positionNode`,
//! `alphaTest`, `alphaMap` and `transparent`.
//!
//! `webgpu_compute_particles_snow` depends on the first. Its collision camera
//! draws the settled flakes with the override, and a flake is wherever its
//! material's `positionNode` puts it.

use std::rc::Rc;

use three_rs::nodes::tsl::{position_local, vec3};
use three_rs::renderer::{RenderTarget, RenderTargetOptions};
use three_rs::{
    plane_geometry, Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene, TextureType, Vector3,
};

/// Four texels in a row, one a column, each filled by a plane.
fn columns(renderer: &mut Renderer, scene: &Scene) -> [f32; 4] {
    let mut options = RenderTargetOptions::default();
    options.texture_type = TextureType::HalfFloat;
    let target = RenderTarget::new_with_options(4, 1, options).unwrap();
    let mut camera = OrthographicCamera::new(-2.0, 2.0, 0.5, -0.5, 0.1, 10.0);
    camera.object.position.z = 5.0;
    camera.look_at(&Vector3::new(0.0, 0.0, 0.0));

    renderer.set_render_target(Some(target.clone()));
    renderer.render(scene, &mut camera);
    renderer.set_render_target(None);
    let (_, _, pixels) = renderer.read_target_pixels_rgba16f(&target).unwrap();
    [pixels[0], pixels[4], pixels[8], pixels[12]]
}

#[test]
fn the_override_takes_what_moves_and_cuts_from_each_source() {
    let mut scene = Scene::new();
    let add = |x: f64, configure: &dyn Fn(&mut MeshBasicNodeMaterial)| {
        let mut material = MeshBasicNodeMaterial::new();
        material.color = Color::from_hex(0x000000);
        configure(&mut material);
        let mesh = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
        mesh.borrow_mut().position.x = x;
        scene.add(&mesh);
    };
    // Cut: the override's opacity is under this material's `alphaTest`.
    add(-1.5, &|material| material.alpha_test = 0.75);
    // Two that start in the first column and are moved out of it, apart.
    add(-1.5, &|material| {
        material.position_node = Some(position_local().add(vec3(1.0, 0.0, 0.0)))
    });
    add(-1.5, &|material| {
        material.position_node = Some(position_local().add(vec3(2.0, 0.0, 0.0)))
    });
    // Blended at the override's opacity.
    add(1.5, &|material| material.transparent = true);

    let mut material = MeshBasicNodeMaterial::new();
    material.opacity = 0.5;
    // Overwritten: only the last source is transparent.
    material.transparent = true;
    scene.override_material = Some(material);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    assert_eq!(columns(&mut renderer, &scene), [0.0, 1.0, 1.0, 0.5]);

    // The override keeps none of it: a source with nothing to give is drawn
    // where its geometry is.
    let mut plain = Scene::new();
    plain.override_material = scene.override_material.take();
    let mesh = Mesh::new(
        Rc::new(plane_geometry(1.0, 1.0, 1, 1)),
        MeshBasicNodeMaterial::new(),
    );
    mesh.borrow_mut().position.x = -1.5;
    plain.add(&mesh);
    assert_eq!(columns(&mut renderer, &plain), [1.0, 0.0, 0.0, 0.0]);
}
