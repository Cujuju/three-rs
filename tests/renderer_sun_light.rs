//! `SunLight`'s shadow drawn: each cascade reads its own tile of the atlas,
//! and the shadow follows the light, not a target.
use std::rc::Rc;
use three_rs::addons::lights::SunLight;
use three_rs::cameras::RenderCamera;
use three_rs::lights::ShadowMapType;
use three_rs::materials::ShadowNodeMaterial;
use three_rs::{
    box_geometry, plane_geometry, Color, Mesh, MeshBasicNodeMaterial, OrthographicCamera, Renderer,
    RendererParameters, Scene, Vector3,
};

const SIZE: usize = 96;

/// A floor seen from above, split between the two cascades by a camera that
/// looks along it, and one post in each. Returns, for each post, whether the
/// floor is dark where its shadow should fall and at the mirrored spot.
fn shadows(renderer: &mut Renderer, light_x: f64) -> [[bool; 2]; 2] {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0xffffff));
    let floor = Mesh::new(
        Rc::new(plane_geometry(40., 40., 1, 1)),
        ShadowNodeMaterial::shadow(Color::from_hex(0), 1.),
    );
    floor
        .borrow_mut()
        .set_rotation(-std::f64::consts::FRAC_PI_2, 0., 0.);
    floor.borrow_mut().receive_shadow = true;
    scene.add(&floor);

    // Tilted 45 degrees, so view depth grows with -z across the floor.
    let mut camera = OrthographicCamera::new(-10., 10., 10., -10., 1., 68.);
    camera.object.position.set(0., 15., 15.);
    camera.look_at(&Vector3::ZERO);
    RenderCamera::update_matrix_world(&mut camera);

    let posts = [6., -10.];
    for z in posts {
        let post = Mesh::new(
            Rc::new(box_geometry(1., 1., 1., 1, 1, 1)),
            MeshBasicNodeMaterial::new(),
        );
        post.borrow_mut().position.set(0., 3., z);
        post.borrow_mut().cast_shadow = true;
        scene.add(&post);
    }

    let light = SunLight::new(Color::from_hex(0xffffff), 1.);
    light.borrow_mut().position.set(light_x, 1., 0.);
    light.borrow_mut().cast_shadow = true;
    scene.add(&light);

    renderer.render(&scene, &mut camera);
    {
        // The posts are on either side of the split.
        let light = light.borrow();
        let shadow = light.light().unwrap().shadow.as_ref().unwrap();
        let split = shadow.cascades.as_ref().unwrap().cascade_data(0).y;
        let depth = |z: f64| (15. * 15. + 15. * (15. - z)) / 450f64.sqrt();
        assert!(depth(posts[0]) < split - 1., "near post against {split}");
        assert!(depth(posts[1]) > split + 1., "far post against {split}");
    }
    let (_, _, rgba) = renderer.read_canvas_pixels().unwrap();
    posts.map(|z| {
        // Three units up and 45 degrees of tilt: three units to the side.
        [-3., 3.].map(|x: f64| {
            let mut p = Vector3::new(-x * light_x.signum(), 0., z);
            p.project(&camera);
            let px = ((p.x + 1.) / 2. * SIZE as f64) as usize;
            let py = ((1. - p.y) / 2. * SIZE as f64) as usize;
            rgba[(py * SIZE + px) * 4] < 60
        })
    })
}

#[test]
fn each_cascade_shadows_its_own_depths() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.shadow_map_enabled = true;
    // VSM too: `SunShadowNode` falls back to PCF rather than blur the atlas.
    for shadow_type in [
        ShadowMapType::Basic,
        ShadowMapType::Pcf,
        ShadowMapType::PcfSoft,
        ShadowMapType::Vsm,
    ] {
        renderer.shadow_map_type = shadow_type;
        for light_x in [-1., 1.] {
            assert_eq!(
                shadows(&mut renderer, light_x),
                [[false, true]; 2],
                "{shadow_type:?}, light at {light_x}"
            );
        }
    }
}
