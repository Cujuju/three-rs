//! `scene.overrideMaterial` on a GPU: what `Renderer.renderObject()` gives it
//! from the material it stands in for. The expected bytes follow from three
//! r188's rules; `webgpu_shadow_contact`'s dump shows the blend state and the
//! missing `DiffuseColor.w = 1.0`.
//!
//! `webgpu_compute_particles_snow` depends on the `positionNode`. Its collision
//! camera draws the settled flakes with the override, and a flake is wherever
//! its material's `positionNode` puts it.

use std::rc::Rc;

use three_rs::nodes::tsl::{float, position_local, vec3};
use three_rs::renderer::RenderTargetOptions;
use three_rs::{
    plane_geometry, Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, ObjectRef,
    OrthographicCamera, PointLight, RenderTarget, Renderer, RendererParameters, Scene, TextureType,
    Vector3,
};

#[path = "../examples/webgpu_shadow_contact.rs"]
#[allow(dead_code)]
mod page;

/// A black override material of half opacity, not marked transparent.
fn half() -> MeshBasicNodeMaterial {
    let mut material = MeshBasicNodeMaterial::new();
    material.color_node = Some(vec3(0.0, 0.0, 0.0));
    material.opacity_node = Some(float(0.5));
    material.depth_test = false;
    material.depth_write = false;
    material
}

fn plane(material: MeshBasicNodeMaterial) -> ObjectRef {
    Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material)
}

/// The alpha in the left and in the right half of `meshes` under `material`.
fn alphas(meshes: &[ObjectRef], material: MeshBasicNodeMaterial) -> [u8; 2] {
    draw(meshes, material).0
}

/// [`alphas`], and how many draws there were.
fn draw(meshes: &[ObjectRef], material: MeshBasicNodeMaterial) -> ([u8; 2], u64) {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_clear_color(Color::from_hex(0x000000), 0.0);
    let mut scene = Scene::new();
    for mesh in meshes {
        scene.add(mesh);
    }
    scene.override_material = Some(material);
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.object.position.z = 5.0;
    let target = RenderTarget::new(8, 8);
    renderer.set_render_target(Some(target.clone()));
    renderer.render(&scene, &mut camera);
    let calls = renderer.info().render.calls;
    let alphas = [1, 6].map(|x| {
        renderer
            .read_render_target_pixels(&target, x, 4, 1, 1, 0)
            .unwrap()[3]
    });
    (alphas, calls)
}

/// Moves a plane to cover the left (-1) or right (1) half.
fn at(x: f64, mesh: ObjectRef) -> ObjectRef {
    mesh.borrow_mut().position.x = 0.5 * x;
    mesh
}

#[test]
fn it_keeps_its_alpha_and_blends_over_opaque_objects() {
    // One plane on the left; two on the right, 0.5 + 0.5 * ( 1 - 0.5 ).
    let own = MeshBasicNodeMaterial::new;
    let meshes = [
        at(-1.0, plane(own())),
        at(1.0, plane(own())),
        at(1.0, plane(own())),
    ];
    let [one, two] = alphas(&meshes, half());
    assert!(one.abs_diff(128) <= 1, "{one}");
    assert!(two.abs_diff(192) <= 1, "{two}");
}

#[test]
fn it_is_drawn_twice_only_for_a_transparent_object() {
    // `DoubleSide` splits in two when `transparent === true`: one draw for the
    // opaque plane and two for the transparent one, of which one is culled.
    let mut transparent = MeshBasicNodeMaterial::new();
    transparent.transparent = true;
    let meshes = [
        at(-1.0, plane(MeshBasicNodeMaterial::new())),
        at(1.0, plane(transparent)),
    ];
    let mut double = half();
    double.side = three_rs::materials::Side::Double;
    let ([opaque, transparent], calls) = draw(&meshes, double);
    assert_eq!(calls, 3);
    assert!(opaque.abs_diff(128) <= 1, "{opaque}");
    assert!(transparent.abs_diff(128) <= 1, "{transparent}");
}

#[test]
fn it_takes_the_objects_position_node_and_alpha_test() {
    // The left plane's `positionNode` moves it to the right half, and its
    // `alphaTest` drops the override's 0.5.
    let mut moved = MeshBasicNodeMaterial::new();
    moved.position_node = Some(position_local().add(vec3(1.0, 0.0, 0.0)));
    let [left, right] = alphas(&[at(-1.0, plane(moved.clone()))], half());
    assert_eq!(left, 0);
    assert!(right.abs_diff(128) <= 1, "{right}");

    moved.alpha_test = 0.6;
    assert_eq!(alphas(&[at(-1.0, plane(moved))], half()), [0, 0]);
}

#[test]
fn it_takes_the_objects_displacement_and_not_its_own() {
    let white = || three_rs::Texture::data_rgba8(1, 1, vec![255; 4]);
    let sphere = |material| {
        Mesh::new(
            Rc::new(three_rs::geometries::sphere_geometry(0.2, 16, 8)),
            material,
        )
    };
    // Radius 0.2 misses both texels read, at x = -0.625 and 0.625; 0.9 covers
    // them: 0.2 + 1 * 0.5 + 0.2.
    let mut displaced = MeshBasicNodeMaterial::new();
    displaced.displacement_map = Some(white());
    displaced.displacement_scale = 0.5;
    displaced.displacement_bias = 0.2;
    for alpha in alphas(&[sphere(displaced)], half()) {
        assert!(alpha.abs_diff(128) <= 1, "{alpha}");
    }

    let mut override_material = half();
    override_material.displacement_map = Some(white());
    let plain = sphere(MeshBasicNodeMaterial::new());
    assert_eq!(alphas(&[plain], override_material), [0, 0]);
}

/// The page's own mask, the shadow it casts, and the four settings that change
/// it. The mask texel and the split into controls come from Kam's port of the
/// page (#367).
#[test]
fn the_contact_shadow_follows_its_settings() {
    let mut app = page::init();
    let color = app.renderer.clear_color();
    app.renderer.set_clear_color(color, 0.375);
    page::render(&mut app);
    // `animate()` puts back what it changed.
    assert!(app.renderer.render_target().is_none());
    assert_eq!(app.renderer.clear_alpha(), 0.375);
    assert!(app.scene.override_material.is_none());
    assert!(app.scene.background.is_some());

    // The box spans y = -0.1 to 0.3 before it turns, so its lower face is 0.2
    // above the floor: 255 * ( 1 - 0.2 / 0.3 ) = 85.
    let mask = |app: &mut page::App| {
        app.renderer
            .read_render_target_pixels(&app.render_target, 358, 256, 1, 1, 0)
            .unwrap()[3]
    };
    assert!(mask(&mut app).abs_diff(85) <= 1);
    let canvas = |app: &mut page::App| app.renderer.read_canvas_pixels().unwrap().2;
    // White floor in `off`, darker in `on`.
    let shadowed = |on: &[u8], off: &[u8]| {
        on.as_chunks::<4>()
            .0
            .iter()
            .zip(off.as_chunks::<4>().0)
            .filter(|(on, off)| off[..3] == [255; 3] && on[0] < 245)
            .count()
    };

    let soft = canvas(&mut app);
    app.u_shadow_opacity.set(vec![0.0]);
    page::render(&mut app);
    let off = canvas(&mut app);
    assert!(shadowed(&soft, &off) > 5000, "{}", shadowed(&soft, &off));

    app.u_shadow_opacity.set(vec![1.0]);
    app.u_blur.set(vec![0.0]);
    page::render(&mut app);
    assert!(soft != canvas(&mut app), "the blur does nothing");

    app.u_darkness.set(vec![0.5]);
    page::render(&mut app);
    assert!(mask(&mut app).abs_diff(43) <= 1);
}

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
    // Every source is blended at the override's opacity, this one too.
    add(1.5, &|material| material.transparent = true);

    let mut material = MeshBasicNodeMaterial::new();
    material.opacity = 0.5;
    // Overwritten, and it blends over an opaque source all the same.
    material.transparent = false;
    scene.override_material = Some(material);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    assert_eq!(columns(&mut renderer, &scene), [0.0, 0.5, 0.5, 0.5]);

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
    assert_eq!(columns(&mut renderer, &plain), [0.5, 0.0, 0.0, 0.0]);
}

#[test]
fn it_takes_the_objects_displacement() {
    // Displaced from z = 0 to -20, behind the far plane.
    let map = three_rs::Texture::new(1, 1, Some(vec![255; 4]));
    let mut displaced = MeshBasicNodeMaterial::new();
    displaced.displacement_map = Some(map);
    displaced.displacement_scale = -20.0;
    let meshes = [
        at(-1.0, plane(displaced)),
        at(1.0, plane(MeshBasicNodeMaterial::new())),
    ];
    let [left, right] = alphas(&meshes, half());
    assert_eq!(left, 0);
    assert!(right.abs_diff(128) <= 1, "{right}");
}

#[test]
fn a_material_can_refuse_it() {
    let mut own = MeshBasicNodeMaterial::new();
    own.allow_override = false;
    let meshes = [
        at(-1.0, plane(own)),
        at(1.0, plane(MeshBasicNodeMaterial::new())),
    ];
    let [left, right] = alphas(&meshes, half());
    assert_eq!(left, 255);
    assert!(right.abs_diff(128) <= 1, "{right}");
}

/// Whether a plane over the first column, turned towards `light`, darkens the
/// floor in the second.
fn casts(material: MeshBasicNodeMaterial, light: ObjectRef) -> bool {
    let scene = Scene::new();
    let floor = MeshBasicNodeMaterial::lambert(Color::from_hex(0xffffff));
    let floor = Mesh::new(Rc::new(plane_geometry(4.0, 4.0, 1, 1)), floor);
    floor.borrow_mut().receive_shadow = true;
    scene.add(&floor);

    let caster = plane(material);
    caster.borrow_mut().position.set(-1.5, 0.0, 1.0);
    caster.borrow_mut().cast_shadow = true;
    scene.add(&caster);

    light.borrow_mut().cast_shadow = true;
    scene.add(&light);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.shadow_map_enabled = true;
    let [_, second, _, fourth] = columns(&mut renderer, &scene);
    assert!(fourth > 0.1, "{fourth}");
    second < 0.01
}

#[test]
fn a_material_that_refuses_it_casts_its_own_faces() {
    // `ShadowNode` overrides with the back faces, of which a plane turned to
    // the light shows none.
    let directional = || {
        let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
        light.borrow_mut().position.set(-4.0, 0.0, 4.0);
        light
    };
    let point = || {
        let light = PointLight::new(Color::from_hex(0xffffff), 100.0, 0.0);
        light.borrow_mut().position.set(-4.5, 0.0, 4.0);
        light
    };
    let white = Color::from_hex(0xffffff);
    for material in [
        MeshBasicNodeMaterial::new(),
        MeshBasicNodeMaterial::lambert(white),
    ] {
        let mut own = material.clone();
        own.allow_override = false;
        assert!(!casts(material.clone(), directional()));
        assert!(casts(own.clone(), directional()));
        assert!(!casts(material, point()));
        assert!(casts(own, point()));
    }
}
