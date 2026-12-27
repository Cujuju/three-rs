//! `InstancedMesh.setMorphAt()` drawn: one geometry whose instances each
//! follow their own row of `morphTexture`, in the scene pass and in the shadow
//! pass.
use std::rc::Rc;
use three_rs::core::BufferAttribute;
use three_rs::{
    plane_geometry, Color, InstancedMesh, Matrix4, MeshBasicNodeMaterial, OrthographicCamera,
    Renderer, RendererParameters, Scene,
};

#[test]
fn instanced_morph_rows_are_independent_and_refresh_without_recompiling() {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(96., 96.);
    let mut camera = OrthographicCamera::new(-1., 1., 1., -1., 0., 2.);
    camera.object.position.z = 1.;
    for relative in [true, false] {
        let mut shape = plane_geometry(0.5, 0.5, 1, 1);
        let p = shape.position().unwrap();
        let mut target = Vec::new();
        for i in 0..p.count() {
            if relative {
                target.extend([0., 0.6, 0.]);
            } else {
                target.extend([p.get_x(i) as f32, p.get_y(i) as f32 + 0.6, 0.]);
            }
        }
        shape.set_morph_attribute("position", vec![BufferAttribute::new(target, 3)]);
        shape.morph_targets_relative = relative;
        let geometry = Rc::new(shape);
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0));
        let object = InstancedMesh::new(geometry.clone(), MeshBasicNodeMaterial::new(), 2);
        let update = |weights: [f64; 2]| {
            let mut node = object.borrow_mut();
            let mesh = node.payload.instanced_mesh_mut().unwrap();
            for (i, weight) in weights.into_iter().enumerate() {
                let mut m = Matrix4::identity();
                m.make_translation(i as f64 - 0.5, -0.3, 0.);
                mesh.set_matrix_at(i, &m);
                mesh.set_morph_at(i, &[weight]);
                assert_eq!(mesh.get_morph_at(i).unwrap(), &[weight as f32]);
            }
            assert!(mesh.get_morph_at(2).is_none());
            mesh.morph_texture().unwrap()
        };
        scene.add(&object);
        let map = update([1., 0.]);
        let first_version = map.version();
        let draw = |renderer: &mut Renderer, camera: &mut OrthographicCamera| {
            renderer.render(&scene, camera);
            let (_, _, rgba) = renderer.read_canvas_pixels().unwrap();
            [(24, 34), (72, 34), (24, 62), (72, 62)].map(|(x, y)| rgba[(y * 96 + x) * 4] > 200)
        };
        assert_eq!(draw(&mut renderer, &mut camera), [true, false, false, true]);
        let cached = renderer.program_cache_lens();
        assert_eq!(update([1., 0.]).version(), first_version);
        let next = update([0., 1.]);
        assert_eq!(next.id(), map.id());
        assert_eq!(next.version(), first_version + 1);
        assert_eq!(draw(&mut renderer, &mut camera), [false, true, true, false]);
        assert_eq!(renderer.program_cache_lens(), cached);
        // A cloned mesh has its own texture even though the geometry is shared.
        let mut copy = object.borrow().payload.instanced_mesh().unwrap().clone();
        copy.set_morph_at(0, &[1.]);
        assert_ne!(copy.morph_texture().unwrap().id(), map.id());
        assert!(three_rs::nodes::morph::get_entry(&geometry)
            .unwrap()
            .morph_texture
            .is_none());
        assert_eq!(draw(&mut renderer, &mut camera), [false, true, true, false]);
    }
}

/// The shadow pass runs the same `setupPosition()`: the caster's shadow falls
/// where its instance's influences move it, under both kinds of shadow map.
#[test]
fn a_morphed_instance_casts_its_morphed_shadow() {
    use three_rs::materials::ShadowNodeMaterial;
    use three_rs::{DirectionalLight, Mesh, PointLight};

    for point in [false, true] {
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        renderer.set_size(96., 96.);
        renderer.shadow_map_enabled = true;
        let mut camera = OrthographicCamera::new(-2., 2., 2., -2., 0., 10.);
        camera.object.position.z = 5.;
        let mut scene = Scene::new();
        scene.set_background(Color::from_hex(0xffffff));

        let catcher = Mesh::new(
            Rc::new(plane_geometry(4., 4., 1, 1)),
            ShadowNodeMaterial::shadow(Color::from_hex(0), 1.),
        );
        catcher.borrow_mut().receive_shadow = true;
        scene.add(&catcher);

        // One unit in front of the catcher, moved up by 0.6 when it morphs.
        let mut shape = plane_geometry(0.5, 0.5, 1, 1);
        let count = shape.position().unwrap().count();
        let up = [0f32, 0.6, 0.].repeat(count);
        shape.set_morph_attribute("position", vec![BufferAttribute::new(up, 3)]);
        shape.morph_targets_relative = true;
        let mut white = MeshBasicNodeMaterial::new();
        white.side = three_rs::materials::Side::Double;
        let caster = InstancedMesh::new(Rc::new(shape), white, 1);
        caster.borrow_mut().cast_shadow = true;
        caster.borrow_mut().position.z = 1.;
        scene.add(&caster);

        // Both throw the shadow one unit to the right; the point light also
        // doubles its height.
        let light = if point {
            PointLight::new(Color::from_hex(0xffffff), 10., 0.)
        } else {
            DirectionalLight::new(Color::from_hex(0xffffff), 1.)
        };
        light.borrow_mut().cast_shadow = true;
        light.borrow_mut().position.set(-1., 0., 2.);
        if !point {
            light.borrow_mut().position.set(-2., 0., 2.);
        }
        scene.add(&light);

        let morphed_y = if point { 1.2 } else { 0.6 };
        let mut shadows = |weight: f64| {
            caster
                .borrow_mut()
                .payload
                .instanced_mesh_mut()
                .unwrap()
                .set_morph_at(0, &[weight]);
            renderer.render(&scene, &mut camera);
            let (_, _, rgba) = renderer.read_canvas_pixels().unwrap();
            [0., morphed_y].map(|y: f64| {
                let (px, py) = ((1. + 2.) * 24., (2. - y) * 24.);
                rgba[(py as usize * 96 + px as usize) * 4] < 50
            })
        };
        assert_eq!(shadows(0.), [true, false], "point: {point}");
        assert_eq!(shadows(1.), [false, true], "point: {point}");
    }
}
