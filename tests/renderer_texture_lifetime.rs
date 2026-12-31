//! Use real main-thread teardown. Rust's test worker exits before process shutdown.
use std::{process::Command, rc::Rc};
use three_rs::nodes::display::{viewport_linear_depth, viewport_shared_texture};
use three_rs::{
    plane_geometry, AmbientLight, Color, ColorSpace, Mesh, MeshBasicNodeMaterial,
    MeshStandardNodeMaterial, OrthographicCamera, RectAreaLight, RenderTarget, Renderer,
    RendererParameters, Scene, Texture,
};

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

fn renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_size(16.0, 16.0);
    renderer
}

fn draw(renderer: &mut Renderer, scene: &Scene) -> [u8; 4] {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 3.0;
    renderer.render(scene, &mut camera);
    renderer.read_canvas_pixels().unwrap().2[..4]
        .try_into()
        .unwrap()
}

fn quad(scene: &Scene, material: MeshBasicNodeMaterial, z: f64) {
    let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
    mesh.borrow_mut().position.z = z;
    scene.add(&mesh);
}

fn external_normal(mut renderer: Renderer) {
    use three_rs::nodes::tsl::{normal_map, texture};
    use three_rs::{DirectionalLight, MeshPhongNodeMaterial};

    let pixels = Texture::new(1, 1, Some(vec![128, 128, 255, 255]));
    let upload = Texture::storage(1, 1);
    renderer.copy_texture_to_texture(&pixels, &upload, None, None);
    let host = Texture::external(upload.with_gpu(Clone::clone), ColorSpace::NoColorSpace);
    let normal = normal_map(texture(&host));
    let weak = Rc::downgrade(normal.as_rc());
    let scene = Scene::new();
    let light = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
    light.borrow_mut().position.z = 3.0;
    scene.add(&light);
    let mut material = MeshPhongNodeMaterial::phong(Color::from_hex(0xffffff));
    material.normal_node = Some(normal);
    quad(&scene, material, 0.0);
    assert!(draw(&mut renderer, &scene)[0] > 0);
    drop((renderer, scene));
    assert!(
        weak.upgrade().is_none(),
        "normal retained after graph teardown"
    );
}

fn shared_scene(case: &str, mut first: Renderer) {
    use three_rs::nodes::reflector_node::{reflector, ReflectorParameters};
    let mut scene = Scene::new();
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 3.0;
    let target = if case == "mirror" {
        scene.set_background(Color::from_hex(0xff0000));
        let mirror = reflector(ReflectorParameters::default());
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(mirror.node().rgb());
        quad(&scene, material, 0.0);
        Some(mirror.target().downgrade())
    } else {
        let mut geometry = plane_geometry(2.0, 2.0, 1, 1);
        let positions = geometry.get_attribute("position").unwrap().clone();
        geometry.set_morph_attribute("position", vec![positions]);
        let shared = Rc::new(geometry);
        for _ in 0..2 {
            let mut material = MeshBasicNodeMaterial::new();
            material.color = Color::from_hex(0xff0000);
            scene.add(&Mesh::new(shared.clone(), material));
        }
        None
    };
    if let Some(target) = &target {
        assert!(target.upgrade().is_some(), "graph must own its reflector");
    }
    let mut render = |renderer: &mut Renderer| {
        renderer.render(&scene, &mut camera);
        assert_eq!(&renderer.read_canvas_pixels().unwrap().2[..4], &RED);
    };
    render(&mut first);
    if case == "morph" {
        assert_eq!(first.info().build.textures_uploaded, 1);
    }
    let mut second = renderer();
    render(&mut second);
    render(&mut first);
    assert_eq!(first.info().build.textures_uploaded, 0);
    drop(second);
    render(&mut first);
    drop(first);
    render(&mut renderer());
    drop(scene);
    if let Some(target) = target {
        assert!(
            target.upgrade().is_none(),
            "reflector retained after graph teardown"
        );
    }
}

fn probe(case: &str) {
    let mut first = renderer();
    match case {
        "mirror" | "morph" => return shared_scene(case, first),
        "external" => return external_normal(first),
        _ => {}
    }
    let scene = Scene::new();
    if case == "rewrite" {
        thread_local! {
            static IMAGE: Texture = Texture::new(1,1,Some(RED.to_vec()));
        }
        IMAGE.with(|image| {
            let source = Texture::new(1, 1, Some(GREEN.to_vec()));
            first.copy_texture_to_texture(&source, image, None, None);
            let mut material = MeshBasicNodeMaterial::new();
            material.map = Some(image.clone());
            quad(&scene, material, 0.0);
            assert_eq!(draw(&mut first, &scene), GREEN);
            image.set_data(RED.to_vec());
            assert_eq!(draw(&mut first, &scene), RED);
        });
        return;
    }
    let white = Color::from_hex(0xffffff);
    match case {
        "physical" | "area" => {
            scene.add(&AmbientLight::new(white, 1.0));
            if case == "area" {
                let light = RectAreaLight::new(white, 2.0, 2.0, 2.0);
                light.borrow_mut().position.z = 2.0;
                scene.add(&light);
            }
            quad(
                &scene,
                MeshStandardNodeMaterial::standard(white, 0.5, 0.0),
                0.0,
            );
        }
        "color" | "depth" => {
            quad(&scene, MeshBasicNodeMaterial::new(), 0.0);
            let mut material = MeshBasicNodeMaterial::new();
            material.transparent = true;
            material.color_node = Some(if case == "color" {
                viewport_shared_texture().rgb()
            } else {
                viewport_linear_depth().swizzle("xxx")
            });
            quad(&scene, material, 1.0);
        }
        _ => unreachable!(),
    }
    let pixel = draw(&mut first, &scene);
    assert!(pixel[0] > 0);
    let mut second = renderer();
    assert_eq!(draw(&mut second, &scene), pixel);
    drop(second);
    assert_eq!(draw(&mut first, &scene), pixel);
    drop(first);
    assert_eq!(draw(&mut renderer(), &scene), pixel);
}

fn sharing() {
    let image = Texture::new(1, 1, Some(RED.to_vec()));
    let scene = Scene::new();
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(image.clone());
    quad(&scene, material, 0.0);
    let mut first = renderer();
    assert_eq!(draw(&mut first, &scene), RED);
    assert_eq!(first.info().build.textures_uploaded, 1);
    {
        let mut second = renderer();
        assert_eq!(draw(&mut second, &scene), RED);
        assert_eq!(second.info().build.textures_uploaded, 1);
        for _ in 0..4 {
            for r in [&mut first, &mut second] {
                assert_eq!(draw(r, &scene), RED);
                assert_eq!(r.info().build.textures_uploaded, 0);
            }
        }
    }
    assert_eq!(draw(&mut first, &scene), RED);
    assert_eq!(first.info().build.textures_uploaded, 0);
    image.with_gpu(|gpu| assert_eq!(gpu.width(), 1));
    image.with_gpu(|_| {
        image.set_data(GREEN.to_vec());
        assert_eq!(draw(&mut first, &scene), GREEN);
    });
    assert_eq!(first.info().build.textures_uploaded, 1);
    image.set_needs_update();
    assert_eq!(draw(&mut first, &scene), GREEN);
    assert_eq!(first.info().build.textures_uploaded, 1);
    image.clone().dispose();
    assert_eq!(draw(&mut first, &scene), GREEN);
    drop(first);
    assert_eq!(draw(&mut renderer(), &scene), GREEN);
}

fn storage_rebind() {
    let texture = Texture::storage(1, 1);
    let scene = Scene::new();
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(texture.clone());
    quad(&scene, material, 0.0);
    let mut first = renderer();
    let mut second = renderer();
    draw(&mut first, &scene);
    let original = texture.with_gpu(Clone::clone);
    draw(&mut second, &scene);
    assert_ne!(texture.with_gpu(Clone::clone), original);
    texture.set_needs_update();
    draw(&mut first, &scene);
    assert_eq!(texture.with_gpu(Clone::clone), original);
}

fn independent_instances() {
    let independent = || {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: three_rs::renderer::BACKENDS,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let mut renderer =
            Renderer::with_instance(RendererParameters::default(), instance).unwrap();
        renderer.set_size(16.0, 16.0);
        renderer
    };
    let mut first = independent();
    let mut second = independent();
    let storage = Texture::storage(1, 1);
    let scene = Scene::new();
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(storage.clone());
    quad(&scene, material, 0.0);

    // Equal allocation order can produce equal wgpu ids. Width distinguishes
    // the actual handles without submitting a foreign texture to either device.
    storage.set_generate_mipmaps(false);
    let mut handles = Vec::new();
    for (renderer, width, pixel) in [(&mut first, 1, RED), (&mut second, 2, GREEN)] {
        storage.set_size(width, 1);
        let source = Texture::new(width, 1, Some(pixel.repeat(width as usize)));
        source.set_generate_mipmaps(false);
        renderer.copy_texture_to_texture(&source, &storage, None, None);
        assert_eq!(draw(renderer, &scene), pixel);
        handles.push(storage.with_gpu(Clone::clone));
    }
    println!(
        "independent wgpu handles compare equal: {}",
        handles[0] == handles[1]
    );
    drop(handles);
    for (renderer, width, pixel) in [(&mut first, 1, RED), (&mut second, 2, GREEN)] {
        storage.set_size(width, 1);
        storage.set_needs_update();
        assert_eq!(draw(renderer, &scene), pixel);
        assert_eq!(storage.with_gpu(wgpu::Texture::width), width);
    }
    drop((first, second));
    assert_eq!(storage.with_gpu(wgpu::Texture::width), 2);
}

fn owned_pixels() {
    let mut renderer = renderer();
    let target = RenderTarget::new(8, 8);
    renderer.init_render_target(&target);
    let color = target.texture();
    let host = Texture::external(color.with_gpu(Clone::clone), ColorSpace::NoColorSpace);
    let src = Texture::new(1, 1, Some(RED.to_vec()));
    let dst = Texture::new(1, 1, Some(GREEN.to_vec()));
    renderer.copy_texture_to_texture(&src, &dst, None, None);
    drop(renderer);
    assert_eq!(color.with_gpu(Clone::clone), host.with_gpu(Clone::clone));
    dst.with_gpu(|gpu| assert_eq!(gpu.width(), 1));
}

fn main() {
    const CHILD: &str = "THREE_RS_TEXTURE_EXIT_CASE";
    if let Ok(case) = std::env::var(CHILD) {
        return probe(&case);
    }
    let mut failed = Vec::new();
    for case in [
        "physical", "area", "color", "depth", "rewrite", "mirror", "morph", "external",
    ] {
        let status = Command::new(std::env::current_exe().unwrap())
            .env(CHILD, case)
            .status()
            .unwrap();
        println!("{case}: {status}");
        if !status.success() {
            failed.push(case);
        }
    }
    assert!(failed.is_empty(), "failed child processes: {failed:?}");
    sharing();
    storage_rebind();
    independent_instances();
    owned_pixels();
}
