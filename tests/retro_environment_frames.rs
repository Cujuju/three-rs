//! `retroPass()` of standard materials with an environment, drawn. The WGSL is
//! gated in `tests/nodes_display_wgsl.rs`; that the equirectangular map is
//! converted and bound, and that changes reach the cached retro materials, is
//! checked here.
//!
//! A white plane facing the camera under a white light, in a red environment:
//! metalness 0 leaves it white, metalness 1 makes it red.
//!
//! One `#[test]`: each `Renderer::new` builds its own device, and cargo runs
//! test functions inside a binary concurrently.

use std::cell::RefCell;
use std::rc::Rc;

use three_rs::geometries::plane_geometry;
use three_rs::materials::MaterialKind;
use three_rs::math::ColorSpace;
use three_rs::nodes::display::{retro_pass, RetroPassOptions};
use three_rs::nodes::pmrem_node::PmremEnvironment;
use three_rs::{
    Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, PerspectiveCamera, RenderPipeline,
    Renderer, RendererParameters, Scene, Texture,
};

const SIZE: u32 = 64;

/// An equirectangular map of one colour.
fn environment(rgb: [u8; 3]) -> PmremEnvironment {
    let texel = [rgb[0], rgb[1], rgb[2], 255];
    PmremEnvironment::from_equirectangular(&Texture::new(8, 4, Some(texel.repeat(32))))
}

#[test]
fn retro_pass_reflects_the_environment() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);

    let material = MeshBasicNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);
    let mesh = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), material);
    let edit = |change: &dyn Fn(&mut MeshBasicNodeMaterial)| {
        let mut object = mesh.borrow_mut();
        change(object.mesh_mut().unwrap().material.as_mut().unwrap());
    };

    let mut scene = Scene::new();
    scene.environment = Some(environment([255, 0, 0]).handle());
    scene.add(&mesh);
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 2.0);
    light.borrow_mut().position.set(0.0, 0.0, 1.0);
    scene.add(&light);

    let camera = PerspectiveCamera::new(90.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 1.0;

    let scene = Rc::new(RefCell::new(scene));
    let retro = retro_pass(
        scene.clone(),
        Rc::new(RefCell::new(camera)),
        RetroPassOptions::default(),
    );
    let mut pipeline = RenderPipeline::new();
    pipeline.output_node = Some(retro.node());

    // Precompiled, the programs still read the converted map.
    retro.pass().compile(&mut renderer);

    // A pixel off the centre, clear of the light's specular highlight.
    let mut pixel = |renderer: &mut Renderer, what: &str| {
        pipeline.render(renderer);
        let (_, _, pixels) = renderer.read_canvas_pixels().unwrap();
        let i = ((20 * SIZE + 20) * 4) as usize;
        let rgb = [pixels[i], pixels[i + 1], pixels[i + 2]];
        println!("{what}: {rgb:?}");
        rgb
    };

    let [r, g, b] = pixel(&mut renderer, "metalness 0");
    assert!(r > 100 && g == r && b == r, "no reflection: {r} {g} {b}");

    // A uniform, so no `needsUpdate`.
    edit(&|material| material.metalness = 1.0);
    let red = pixel(&mut renderer, "metalness 1, red scene.environment");
    assert!(red[0] > 100 && red[1] < 40 && red[2] < 40, "{red:?}");

    // The cached retro material follows the scene's new environment.
    scene.borrow_mut().environment = Some(environment([0, 255, 0]).handle());
    let green = pixel(&mut renderer, "green scene.environment");
    assert!(
        green[1] > 100 && green[0] < 40 && green[2] < 40,
        "{green:?}"
    );

    // An sRGB map is decoded once: 128 is 0.216 linear, of the 0.645 the white
    // plane showed, which is 104 again (45 if it were decoded twice).
    let grey_map = Texture::new(8, 4, Some([128, 128, 128, 255].repeat(32)));
    grey_map.set_color_space(ColorSpace::Srgb);
    let grey_environment = PmremEnvironment::from_equirectangular(&grey_map);
    scene.borrow_mut().environment = Some(grey_environment.handle());
    let grey = pixel(&mut renderer, "sRGB grey scene.environment");
    assert!((100..115).contains(&grey[0]), "{grey:?}");

    // `scene.overrideMaterial` is what is drawn, so its map is converted.
    scene.borrow_mut().override_material = Some(MeshBasicNodeMaterial::standard(
        Color::from_hex(0xffffff),
        1.0,
        1.0,
    ));
    scene.borrow_mut().environment = Some(environment([255, 0, 0]).handle());
    edit(&|material| material.kind = MaterialKind::Basic);
    let overridden = pixel(&mut renderer, "red scene.environment, override material");
    assert!(overridden[0] > 100 && overridden[1] < 40, "{overridden:?}");
    scene.borrow_mut().override_material = None;
    edit(&|material| {
        material.kind = MaterialKind::Standard;
        material.set_needs_update();
    });

    // The material's own map wins over the scene's.
    edit(&|material| {
        material.pmrem_env = Some(environment([0, 0, 255]).handle());
        material.set_needs_update();
    });
    let blue = pixel(&mut renderer, "blue envMap");
    assert!(blue[2] > 100 && blue[0] < 40 && blue[1] < 40, "{blue:?}");

    // At zero metalness the first mix leaves white. Only Phong's final
    // multiply can make it blue. A scene map alone left it white above.
    edit(&|material| material.metalness = 0.0);
    assert_eq!(pixel(&mut renderer, "blue envMap, metalness 0"), blue);

    // `dispose()` drops the cache; the next frame makes it again, also from
    // programs compiled before it.
    retro.dispose();
    assert_eq!(pixel(&mut renderer, "after dispose()"), blue);
    retro.dispose();
    retro.pass().compile(&mut renderer);
    retro.dispose();
    assert_eq!(pixel(&mut renderer, "after compile(), dispose()"), blue);

    // Each `dispose()` lets go of the programs and cubes before it, though the
    // source material is drawn every frame.
    let mut held = Vec::new();
    for _ in 0..4 {
        retro.dispose();
        pixel(&mut renderer, "disposed again");
        pixel(&mut renderer, "and swept");
        held.push(renderer.info().memory.textures);
    }
    assert!(held.iter().all(|count| *count == held[0]), "{held:?}");
}
