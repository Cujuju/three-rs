//! Shared GPU uploads for cloned `Texture` handles (issue #22).
//!
//! One test function: each renderer builds its own device, and cargo runs test
//! functions inside a binary concurrently. Scenarios run in sequence under one
//! renderer, catching panics so every failure is reported in one run.

use std::rc::Rc;

use three_rs::core::BufferAttribute;
use three_rs::math::{Box2, Vector2};
use three_rs::nodes::display::EnvMapCdfGenerator;
use three_rs::nodes::tsl::{
    float, instance_index, storage_texture, texture, texture_array, texture_level, texture_store,
    uint, uv, vec2_join, vec4_join,
};
use three_rs::nodes::{ComputeFlow, NodeRef};
use three_rs::textures::{Image, MinFilter, TextureFilter, Wrapping};
use three_rs::{
    plane_geometry, ColorSpace, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
    Renderer, RendererParameters, Scene, Texture,
};

const SIZE: u32 = 32;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const YELLOW: [u8; 4] = [255, 255, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const MID_GREY: [u8; 4] = [128, 128, 128, 255];

const BC1_RED: [u8; 8] = [0x00, 0xf8, 0x00, 0xf8, 0x00, 0x00, 0x00, 0x00];
const BC1_GREEN: [u8; 8] = [0xe0, 0x07, 0xe0, 0x07, 0x00, 0x00, 0x00, 0x00];
const BC1_BLUE: [u8; 8] = [0x1f, 0x00, 0x1f, 0x00, 0x00, 0x00, 0x00, 0x00];

type Scenario = (&'static str, fn(&mut Renderer, &mut OrthographicCamera));

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
    camera.node.borrow_mut().position.z = 10.0;
    camera.update_matrix_world();
    camera
}

/// 4x4 RGBA8 image with distinct coloured quadrants (rows top-down):
/// top-left RED, top-right GREEN, bottom-left BLUE, bottom-right YELLOW.
fn quadrant_rgba() -> Vec<u8> {
    let mut bytes = Vec::with_capacity(4 * 4 * 4);
    for y in 0..4 {
        for x in 0..4 {
            let color = match (y < 2, x < 2) {
                (true, true) => RED,
                (true, false) => GREEN,
                (false, true) => BLUE,
                (false, false) => YELLOW,
            };
            bytes.extend_from_slice(&color);
        }
    }
    bytes
}

fn solid_texture(rgba: [u8; 4]) -> Texture {
    Texture::new(4, 4, Some(rgba.repeat(16)))
}

fn solid_mipmaps(rgba: [u8; 4]) -> Vec<Image> {
    vec![
        Image::rgba8(4, 4, rgba.repeat(16)),
        Image::rgba8(2, 2, rgba.repeat(4)),
        Image::rgba8(1, 1, rgba.to_vec()),
    ]
}

fn bc1_mip(width: u32, height: u32, block: [u8; 8]) -> Image {
    let blocks = width.div_ceil(4) * height.div_ceil(4);
    Image {
        width,
        height,
        data: block.repeat(blocks as usize),
    }
}

/// A plane whose `uv1` points at `(0.75, 0.25)` everywhere (bottom-right
/// quadrant when `flip_y = true`).
fn quad_mesh(material: MeshBasicNodeMaterial, x: f64, y: f64, scale: f64) -> ObjectRef {
    let mut geo = plane_geometry(scale, scale, 1, 1);
    geo.set_attribute(
        "uv1",
        BufferAttribute::new(vec![0.75, 0.25, 0.75, 0.25, 0.75, 0.25, 0.75, 0.25], 2),
    );
    let mesh = Mesh::new(Rc::new(geo), Some(material));
    mesh.borrow_mut().position.set(x, y, 0.0);
    mesh
}

fn set_color_node(mesh: &ObjectRef, node: Option<NodeRef>) {
    let mut object = mesh.borrow_mut();
    let material = object
        .mesh_mut()
        .and_then(|mesh| mesh.material.as_mut())
        .expect("three-rs: the plane has a material");
    material.color_node = node;
    material.set_needs_update();
}

fn pixel(renderer: &mut Renderer, x: u32, y: u32) -> [u8; 3] {
    let (w, _, pixels) = renderer.read_canvas_pixels().unwrap();
    let at = (y as usize * w as usize + x as usize) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

fn same_gpu(a: &Texture, b: &Texture) -> bool {
    a.with_gpu(|ga| b.with_gpu(|gb| ga == gb))
}

fn clear_scene(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let empty = Scene::new();
    for _ in 0..6 {
        renderer.render(&empty, &mut *camera);
    }
    assert_eq!(
        renderer.info().memory.textures,
        0,
        "all textures must be evicted between scenarios"
    );
    assert_eq!(
        renderer.texture_cache_lens(),
        (0, 0),
        "sweep must prune both textures_2d and texture_2d_uploads"
    );
}

#[test]
fn shared_texture_clones_and_lifecycle() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    let mut camera = camera();

    let scenarios: &[Scenario] = &[
        ("clones_share_one_upload", clones_share_one_upload),
        (
            "non_splitting_and_splitting_settings",
            non_splitting_and_splitting_settings,
        ),
        (
            "set_mipmaps_waits_for_needs_update",
            set_mipmaps_waits_for_needs_update,
        ),
        (
            "uncloned_settings_wait_for_version",
            uncloned_settings_wait_for_version,
        ),
        (
            "copy_destination_isolation_and_multi_renderer",
            copy_destination_isolation_and_multi_renderer,
        ),
        (
            "copy_detach_ignores_unflagged_changes",
            copy_detach_ignores_unflagged_changes,
        ),
        (
            "copy_detach_compressed_and_array",
            copy_detach_compressed_and_array,
        ),
        (
            "split_rejoin_needs_update_and_set_data",
            split_rejoin_needs_update_and_set_data,
        ),
        (
            "storage_texture_set_data_and_clones",
            storage_texture_set_data_and_clones,
        ),
        (
            "drop_order_and_sweep_prunes_map",
            drop_order_and_sweep_prunes_map,
        ),
        (
            "resizing_does_not_grow_upload_map",
            resizing_does_not_grow_upload_map,
        ),
        (
            "compressed_clones_share_upload",
            compressed_clones_share_upload,
        ),
        (
            "rewriting_in_place_moves_the_key",
            rewriting_in_place_moves_the_key,
        ),
        (
            "detached_copy_destination_is_not_shared",
            detached_copy_destination_is_not_shared,
        ),
        (
            "env_map_install_gets_a_new_content_id",
            env_map_install_gets_a_new_content_id,
        ),
    ];

    let mut failures = Vec::new();
    for &(name, run) in scenarios {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(&mut renderer, &mut camera);
            clear_scene(&mut renderer, &mut camera);
        }));
        if let Err(payload) = result {
            let msg = payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| payload.downcast_ref::<&str>().copied())
                .unwrap_or("non-string panic");
            failures.push(format!("  - {name}: {msg}"));
            // Recreate the renderer in case the panic unwound out of `render()`
            // with non-zero `call_depth`.
            renderer =
                Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
            renderer.set_pixel_ratio(1.0);
            renderer.set_size(SIZE as f64, SIZE as f64);
        }
    }

    assert!(
        failures.is_empty(),
        "{} scenario(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// N clones with compatible upload settings share 1 GPU texture and 1 upload;
/// sampler state, UV transforms and `channel` stay per clone.
/// Fails without upload sharing.
fn clones_share_one_upload(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let orig = Texture::new(4, 4, Some(quadrant_rgba()));
    orig.set_mag_filter(TextureFilter::Nearest);
    orig.set_min_filter(MinFilter::Nearest);

    let c1 = orig.clone_texture();
    c1.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    c1.set_mag_filter(TextureFilter::Linear);
    c1.set_min_filter(MinFilter::LinearMipmapLinear);
    c1.set_anisotropy(4);

    let c2 = orig.clone_texture();
    c2.set_repeat(0.5, 0.5);
    c2.set_offset(0.5, 0.5);

    let c3 = orig.clone_texture();
    c3.set_channel(1);

    let scene = Scene::new();
    for (tex, (x, y)) in [
        (&orig, (-0.5, 0.5)),
        (&c1, (0.5, 0.5)),
        (&c2, (-0.5, -0.5)),
        (&c3, (0.5, -0.5)),
    ] {
        let mut mat = MeshBasicNodeMaterial::new();
        mat.map = Some(tex.clone());
        scene.add(&quad_mesh(mat, x, y, 1.0));
    }

    renderer.render(&scene, &mut *camera);
    assert_eq!(renderer.info().build.textures_uploaded, 1);
    assert_eq!(renderer.info().memory.textures, 1);
    assert!(same_gpu(&orig, &c1));
    assert!(same_gpu(&orig, &c2));
    assert!(same_gpu(&orig, &c3));

    assert_eq!(pixel(renderer, 4, 4), [255, 0, 0], "orig top-left RED");
    assert_eq!(
        pixel(renderer, 4, 24),
        [0, 255, 0],
        "c2 UV transform samples GREEN"
    );
    assert_eq!(
        pixel(renderer, 24, 24),
        [255, 255, 0],
        "c3 channel 1 samples YELLOW"
    );

    renderer.render(&scene, &mut *camera);
    assert_eq!(renderer.info().build.total(), 0);
}

/// Non-splitting settings share; upload-affecting settings split with
/// observable pixel / descriptor differences.
fn non_splitting_and_splitting_settings(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    // Non-splitting: LinearSrgb vs NoColorSpace, premultiply_alpha, and
    // generate_mipmaps when manual mipmaps are supplied.
    {
        let base = Texture::new(4, 4, Some(quadrant_rgba()));
        let linear = base.clone_texture();
        linear.set_color_space(ColorSpace::LinearSrgb);
        let premul = base.clone_texture();
        premul.set_premultiply_alpha(true);

        let manual_a = Texture::new(4, 4, Some(BLUE.repeat(16)));
        manual_a.set_mipmaps(solid_mipmaps(BLUE));
        let manual_b = manual_a.clone_texture();
        manual_b.set_generate_mipmaps(false);

        let scene = Scene::new();
        for tex in [&base, &linear, &premul, &manual_a, &manual_b] {
            let mut mat = MeshBasicNodeMaterial::new();
            mat.color_node = Some(texture(tex));
            scene.add(&quad_mesh(mat, 0.0, 0.0, 2.0));
        }

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 2);
        assert_eq!(renderer.info().memory.textures, 2);
        assert!(same_gpu(&base, &linear), "LinearSrgb vs NoColorSpace share");
        assert!(same_gpu(&base, &premul), "premultiply_alpha shares");
        assert!(
            same_gpu(&manual_a, &manual_b),
            "generate_mipmaps ignored when mipmaps are supplied"
        );
    }
    clear_scene(renderer, camera);

    // sRGB vs NoColorSpace: distinct GPU textures and distinct luminance.
    {
        let linear = solid_texture(MID_GREY);
        let srgb = linear.clone_texture();
        srgb.set_color_space(ColorSpace::Srgb);

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&linear));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&srgb));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 2);
        assert_eq!(renderer.info().memory.textures, 2);
        assert!(!same_gpu(&linear, &srgb));
        let lin_px = pixel(renderer, 8, 16);
        let srgb_px = pixel(renderer, 24, 16);
        assert!(
            lin_px[0] > srgb_px[0] + 40,
            "sRGB transfer must produce a darker sample than linear: linear={lin_px:?} srgb={srgb_px:?}"
        );
    }
    clear_scene(renderer, camera);

    // Format (Rgba8Unorm vs Bgra8Unorm): red bytes sample blue as BGRA.
    {
        let rgba = solid_texture(RED);
        let bgra = rgba.clone_texture();
        bgra.set_format(wgpu::TextureFormat::Bgra8Unorm);

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&rgba));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&bgra));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 2);
        assert_eq!(renderer.info().memory.textures, 2);
        assert!(!same_gpu(&rgba, &bgra));
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0], "RGBA samples RED");
        assert_eq!(pixel(renderer, 24, 16), [0, 0, 255], "BGRA samples BLUE");
    }
    clear_scene(renderer, camera);

    // flip_y, manual mipmaps, and size all split with pixel differences.
    {
        let base = Texture::new(4, 4, Some(quadrant_rgba()));
        base.set_mag_filter(TextureFilter::Nearest);
        base.set_min_filter(MinFilter::Nearest);

        let unflipped = base.clone_texture();
        unflipped.set_flip_y(false);

        let manual = base.clone_texture();
        manual.set_mipmaps(solid_mipmaps(BLUE));

        // 2x2 reads the first 16 bytes of `quadrant_rgba()` (row 0 = RED, RED,
        // GREEN, GREEN): with `flip_y = true`, top row is RED and bottom row
        // is GREEN.
        let sized = base.clone_texture();
        sized.set_size(2, 2);

        let scene = Scene::new();
        for (tex, (x, y)) in [
            (&base, (-0.5, 0.5)),
            (&unflipped, (0.5, 0.5)),
            (&manual, (-0.5, -0.5)),
            (&sized, (0.5, -0.5)),
        ] {
            let mut mat = MeshBasicNodeMaterial::new();
            mat.color_node = Some(texture(tex));
            scene.add(&quad_mesh(mat, x, y, 1.0));
        }

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 4);
        assert_eq!(renderer.info().memory.textures, 4);
        assert!(!same_gpu(&base, &unflipped));
        assert!(!same_gpu(&base, &manual));
        assert!(!same_gpu(&base, &sized));
        assert_eq!(sized.with_gpu(|g| (g.width(), g.height())), (2, 2));

        assert_eq!(pixel(renderer, 4, 4), [255, 0, 0], "base flipped RED");
        assert_eq!(pixel(renderer, 20, 4), [0, 0, 255], "unflipped BLUE");
        assert_eq!(pixel(renderer, 4, 24), [0, 0, 255], "manual mips BLUE");
        assert_eq!(pixel(renderer, 20, 20), [255, 0, 0], "2x2 top row RED");
        assert_eq!(pixel(renderer, 20, 28), [0, 255, 0], "2x2 bottom row GREEN");
    }
    clear_scene(renderer, camera);

    // generate_mipmaps (true vs false) splits and changes mip count.
    {
        let with_mips = Texture::new(4, 4, Some(quadrant_rgba()));
        with_mips.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
        with_mips.set_repeat(16.0, 16.0);
        with_mips.set_min_filter(MinFilter::LinearMipmapLinear);

        let no_mips = with_mips.clone_texture();
        no_mips.set_generate_mipmaps(false);

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.map = Some(with_mips.clone());
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.map = Some(no_mips.clone());
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 2);
        assert_eq!(renderer.info().memory.textures, 2);
        assert!(!same_gpu(&with_mips, &no_mips));
        assert_eq!(with_mips.with_gpu(|g| g.mip_level_count()), 3);
        assert_eq!(no_mips.with_gpu(|g| g.mip_level_count()), 1);
    }
    clear_scene(renderer, camera);

    // mipmaps_auto_update splits too: the clone's levels stay empty.
    {
        let auto = solid_texture(RED);
        auto.set_generate_mipmaps(true);
        auto.set_min_filter(MinFilter::LinearMipmapLinear);
        let manual = auto.clone_texture();
        manual.set_mipmaps_auto_update(false);

        let scene = Scene::new();
        for (tex, x) in [(&auto, -0.5), (&manual, 0.5)] {
            let mut mat = MeshBasicNodeMaterial::new();
            mat.color_node = Some(texture_level(tex, uv(), float(1.0)));
            scene.add(&quad_mesh(mat, x, 0.0, 1.0));
        }
        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&auto, &manual));
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0], "generated level");
        assert_eq!(pixel(renderer, 24, 16), [0, 0, 0], "level never written");
    }
}

/// `set_mipmaps` without `set_needs_update()` changes nothing already drawn.
fn set_mipmaps_waits_for_needs_update(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    // Draw red `a` and clone `b`, `a.set_mipmaps(blue)` without
    // `set_needs_update()`, `b.set_data(green)` -> `a` stays red, `b` green.
    {
        let a = solid_texture(RED);
        let b = a.clone_texture();

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&a));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&b));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert!(same_gpu(&a, &b));

        a.set_mipmaps(solid_mipmaps(BLUE));
        b.set_data(GREEN.repeat(16));
        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&a, &b));
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0], "case A: a stays RED");
        assert_eq!(
            pixel(renderer, 24, 16),
            [0, 255, 0],
            "case A: b turns GREEN"
        );
    }
    clear_scene(renderer, camera);

    // Draw `a` with red manual mipmaps, `a.set_mipmaps(blue)` (no
    // `set_needs_update`), `b = a.clone_texture()`, draw `b` -> `b` is blue.
    {
        let a = Texture::new(4, 4, Some(RED.repeat(16)));
        a.set_mipmaps(solid_mipmaps(RED));

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&a));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);

        a.set_mipmaps(solid_mipmaps(BLUE));
        let b = a.clone_texture();
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&b));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&a, &b));
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0], "case B: a stays RED");
        assert_eq!(pixel(renderer, 24, 16), [0, 0, 255], "case B: b draws BLUE");

        // Once `a` calls `set_needs_update()`, it reuses `b`'s BLUE upload.
        a.set_needs_update();
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 0);
        assert_eq!(renderer.info().memory.textures, 1);
        assert!(same_gpu(&a, &b));
        assert_eq!(pixel(renderer, 8, 16), [0, 0, 255]);
    }
}

/// Uncloned textures wait for `version` to move before applying changed
/// settings, and `set_needs_update()` with nothing changed still re-uploads
/// and republishes an unpublished copy destination.
fn uncloned_settings_wait_for_version(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    // Copy destination survives `set_premultiply_alpha`; later
    // `set_needs_update()` rewrites CPU RED into place and republishes it.
    {
        let src = solid_texture(BLUE);
        let dst = solid_texture(RED);
        renderer.copy_texture_to_texture(&src, &dst, None, None);

        let scene = Scene::new();
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color_node = Some(texture(&dst));
        scene.add(&quad_mesh(mat, -0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        let before = dst.with_gpu(|g| g.clone());
        assert_eq!(pixel(renderer, 8, 16), [0, 0, 255]);

        dst.set_premultiply_alpha(true);
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 0);
        assert!(dst.with_gpu(|g| g == &before));
        assert_eq!(pixel(renderer, 8, 16), [0, 0, 255]);

        // `set_needs_update()` with the same key writes CPU RED back in place
        // and republishes the upload so a fresh clone shares it.
        dst.set_needs_update();
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert!(dst.with_gpu(|g| g == &before));
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);

        let clone = dst.clone_texture();
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&clone));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));
        renderer.render(&scene, &mut *camera);
        assert_eq!(
            renderer.info().build.textures_uploaded,
            0,
            "republished upload must be shared by a later clone"
        );
        assert!(same_gpu(&dst, &clone));
        assert_eq!(pixel(renderer, 24, 16), [255, 0, 0]);
    }
    clear_scene(renderer, camera);

    // `set_flip_y` waits for `set_needs_update()`.
    {
        let tex = Texture::new(4, 4, Some(quadrant_rgba()));
        tex.set_mag_filter(TextureFilter::Nearest);
        tex.set_min_filter(MinFilter::Nearest);

        let scene = Scene::new();
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color_node = Some(texture(&tex));
        scene.add(&quad_mesh(mat, 0.0, 0.0, 2.0));

        renderer.render(&scene, &mut *camera);
        let before = tex.with_gpu(|g| g.clone());
        assert_eq!(pixel(renderer, 8, 8), [255, 0, 0]);

        tex.set_flip_y(false);
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 0);
        assert!(tex.with_gpu(|g| g == &before));
        assert_eq!(pixel(renderer, 8, 8), [255, 0, 0]);

        tex.set_needs_update();
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert!(tex.with_gpu(|g| g == &before));
        assert_eq!(pixel(renderer, 8, 8), [0, 0, 255]);
    }
    clear_scene(renderer, camera);

    // `set_size` larger without new data / `set_needs_update()` does not panic.
    {
        let tex = solid_texture(RED);
        let scene = Scene::new();
        let mut mat = MeshBasicNodeMaterial::new();
        mat.color_node = Some(texture(&tex));
        scene.add(&quad_mesh(mat, 0.0, 0.0, 2.0));

        renderer.render(&scene, &mut *camera);
        let before = tex.with_gpu(|g| g.clone());
        assert_eq!(pixel(renderer, 16, 16), [255, 0, 0]);

        tex.set_size(8, 8);
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 0);
        assert!(tex.with_gpu(|g| g == &before));
        assert_eq!(pixel(renderer, 16, 16), [255, 0, 0]);
    }
}

/// GPU-written copy destinations never share across clones or across two
/// independent renderers.
fn copy_destination_isolation_and_multi_renderer(
    renderer: &mut Renderer,
    camera: &mut OrthographicCamera,
) {
    let half_region = Box2::new(Vector2::new(0.0, 0.0), Vector2::new(2.0, 4.0));
    let right_pos = Vector2::new(2.0, 0.0);

    // Copy into A, clone A, copy into A again: first copy survives on A, clone
    // shows CPU image.
    {
        let green_half = Texture::new(2, 4, Some(GREEN.repeat(8)));
        let blue_half = Texture::new(2, 4, Some(BLUE.repeat(8)));
        let a = solid_texture(RED);
        a.set_mag_filter(TextureFilter::Nearest);
        a.set_min_filter(MinFilter::Nearest);

        renderer.copy_texture_to_texture(&green_half, &a, Some(&half_region), None);
        let b = a.clone_texture();
        renderer.copy_texture_to_texture(&blue_half, &a, Some(&half_region), Some(&right_pos));

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&a));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&b));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&a, &b));
        assert_eq!(pixel(renderer, 4, 16), [0, 255, 0], "first copy kept");
        assert_eq!(pixel(renderer, 12, 16), [0, 0, 255], "second copy");
        assert_eq!(pixel(renderer, 24, 16), [255, 0, 0], "clone CPU RED");
    }
    clear_scene(renderer, camera);

    // Render A, copy into A, then clone A: A keeps handle & copy, clone shows CPU.
    {
        let src = solid_texture(BLUE);
        let a = solid_texture(RED);
        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&a));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        let before = a.with_gpu(|g| g.clone());

        renderer.copy_texture_to_texture(&src, &a, None, None);
        let b = a.clone_texture();
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&b));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert!(a.with_gpu(|g| g == &before));
        assert!(!same_gpu(&a, &b));
        assert_eq!(pixel(renderer, 8, 16), [0, 0, 255], "A shows copy");
        assert_eq!(pixel(renderer, 24, 16), [255, 0, 0], "B shows CPU");
    }
    clear_scene(renderer, camera);

    // Shared `a` and `b` in two renderers (r1 and r2): copying twice into `b`
    // in r1 detaches `b` cleanly and preserves both copies; copying into `b` in
    // r2 also keeps `a` RED in r2.
    {
        let mut r2 =
            Renderer::new(RendererParameters::default()).expect("a second wgpu adapter and device");
        r2.set_pixel_ratio(1.0);
        r2.set_size(SIZE as f64, SIZE as f64);

        let green_half = Texture::new(2, 4, Some(GREEN.repeat(8)));
        let blue_half = Texture::new(2, 4, Some(BLUE.repeat(8)));
        let a = solid_texture(RED);
        a.set_mag_filter(TextureFilter::Nearest);
        a.set_min_filter(MinFilter::Nearest);
        let b = a.clone_texture();
        let blue = solid_texture(BLUE);

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&a));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&b));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        r2.render(&scene, &mut *camera);
        assert_eq!(renderer.info().memory.textures, 1);
        assert_eq!(r2.info().memory.textures, 1);

        renderer.copy_texture_to_texture(&green_half, &b, Some(&half_region), None);
        renderer.copy_texture_to_texture(&blue_half, &b, Some(&half_region), Some(&right_pos));
        r2.copy_texture_to_texture(&blue, &b, None, None);

        renderer.render(&scene, &mut *camera);
        r2.render(&scene, &mut *camera);

        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0], "r1: a stays RED");
        assert_eq!(pixel(renderer, 20, 16), [0, 255, 0], "r1: b first copy");
        assert_eq!(pixel(renderer, 28, 16), [0, 0, 255], "r1: b second copy");
        assert_eq!(pixel(&mut r2, 8, 16), [255, 0, 0], "r2: a stays RED");
        assert_eq!(pixel(&mut r2, 24, 16), [0, 0, 255], "r2: b is BLUE");
    }
}

/// Detaching a shared copy destination ignores
/// unflagged `set_flip_y`, `set_mipmaps`, and `set_size` changes.
fn copy_detach_ignores_unflagged_changes(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    // 1a. Unflagged `set_flip_y(false)` must not flip `b` on copy detach.
    {
        let white_dot = Texture::data_rgba8(1, 1, WHITE.to_vec());
        let a = Texture::new(4, 4, Some(quadrant_rgba()));
        a.set_mag_filter(TextureFilter::Nearest);
        a.set_min_filter(MinFilter::Nearest);
        let b = a.clone_texture();

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&a));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&b));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert!(same_gpu(&a, &b));

        b.set_flip_y(false);
        renderer.copy_texture_to_texture(&white_dot, &b, None, None);

        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&a, &b));
        assert_eq!(pixel(renderer, 4, 10), [255, 0, 0], "a top-left RED");
        assert_eq!(
            pixel(renderer, 20, 10),
            [255, 0, 0],
            "b must stay flipped (top-left RED, not BLUE)"
        );
        assert_eq!(
            pixel(renderer, 18, 22),
            [255, 255, 255],
            "b copied texel at GPU (0, 0) is WHITE"
        );
    }
    clear_scene(renderer, camera);

    // 1b. Unflagged `set_mipmaps(GREEN)` must not replace uncopied texels.
    {
        let blue_dot = Texture::data_rgba8(1, 1, BLUE.to_vec());
        let a = solid_texture(RED);
        a.set_mag_filter(TextureFilter::Nearest);
        a.set_min_filter(MinFilter::Nearest);
        let b = a.clone_texture();

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&a));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&b));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        b.set_mipmaps(solid_mipmaps(GREEN));
        renderer.copy_texture_to_texture(&blue_dot, &b, None, None);

        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&a, &b));
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0], "a stays RED");
        assert_eq!(
            pixel(renderer, 18, 22),
            [0, 0, 255],
            "b copied texel is BLUE"
        );
        assert_eq!(
            pixel(renderer, 28, 12),
            [255, 0, 0],
            "b uncopied texels stay RED, not GREEN"
        );
    }
    clear_scene(renderer, camera);

    // 1c. Unflagged `set_size(8, 8)` must not panic or resize `b` on copy detach.
    {
        let blue_dot = Texture::data_rgba8(1, 1, BLUE.to_vec());
        let a = solid_texture(RED);
        a.set_mag_filter(TextureFilter::Nearest);
        a.set_min_filter(MinFilter::Nearest);
        let b = a.clone_texture();

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&a));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&b));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        b.set_size(8, 8);
        renderer.copy_texture_to_texture(&blue_dot, &b, None, None);

        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&a, &b));
        assert_eq!(b.with_gpu(|g| (g.width(), g.height())), (4, 4));
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0], "a stays RED");
        assert_eq!(
            pixel(renderer, 18, 22),
            [0, 0, 255],
            "b copied texel is BLUE"
        );
        assert_eq!(
            pixel(renderer, 28, 12),
            [255, 0, 0],
            "b uncopied texels stay RED"
        );
    }
}

/// Detaching copies every mip level and array layer for
/// array and block-compressed textures (including sub-block mips 2x2 and 1x1).
fn copy_detach_compressed_and_array(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    // Mip 1 differs from mip 0, so a copy that stops at mip 0 shows.
    {
        let a = solid_texture(RED);
        a.set_generate_mipmaps(false);
        a.set_mipmaps(vec![
            Image::rgba8(4, 4, RED.repeat(16)),
            Image::rgba8(2, 2, YELLOW.repeat(4)),
            Image::rgba8(1, 1, YELLOW.to_vec()),
        ]);
        let b = a.clone_texture();
        let scene = Scene::new();
        for (tex, x) in [(&a, -0.5), (&b, 0.5)] {
            let mut material = MeshBasicNodeMaterial::new();
            material.color_node = Some(texture_level(tex, uv(), float(1.0)));
            scene.add(&quad_mesh(material, x, 0.0, 1.0));
        }
        renderer.render(&scene, &mut *camera);
        assert!(same_gpu(&a, &b));

        renderer.copy_texture_to_texture(&solid_texture(BLUE), &b, None, None);
        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&a, &b));
        assert_eq!(pixel(renderer, 24, 16), [255, 255, 0], "b keeps its mip 1");
    }
    clear_scene(renderer, camera);

    // Uncompressed 2-layer array with 2 mips: layer 0 RED, layer 1 GREEN.
    {
        let mut mip0 = Vec::with_capacity(4 * 4 * 4 * 2);
        mip0.extend_from_slice(&RED.repeat(16));
        mip0.extend_from_slice(&GREEN.repeat(16));
        let mut mip1 = Vec::with_capacity(2 * 2 * 4 * 2);
        mip1.extend_from_slice(&RED.repeat(4));
        mip1.extend_from_slice(&GREEN.repeat(4));

        let a = Texture::compressed_array(
            vec![
                Image {
                    width: 4,
                    height: 4,
                    data: mip0,
                },
                Image {
                    width: 2,
                    height: 2,
                    data: mip1,
                },
            ],
            4,
            4,
            2,
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let b = a.clone_texture();

        let scene = Scene::new();
        for (tex, layer, (x, y)) in [
            (&a, 0.0, (-0.5, 0.5)),
            (&a, 1.0, (0.5, 0.5)),
            (&b, 0.0, (-0.5, -0.5)),
            (&b, 1.0, (0.5, -0.5)),
        ] {
            let mut mat = MeshBasicNodeMaterial::new();
            mat.color_node = Some(texture_array(tex, uv(), float(layer)));
            scene.add(&quad_mesh(mat, x, y, 1.0));
        }

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert!(same_gpu(&a, &b));

        let blue = solid_texture(BLUE);
        renderer.copy_texture_to_texture(&blue, &b, None, None);

        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&a, &b));
        assert_eq!(pixel(renderer, 8, 8), [255, 0, 0], "a layer 0 stays RED");
        assert_eq!(pixel(renderer, 24, 8), [0, 255, 0], "a layer 1 stays GREEN");
        assert_eq!(pixel(renderer, 8, 24), [0, 0, 255], "b layer 0 turns BLUE");
        assert_eq!(
            pixel(renderer, 24, 24),
            [0, 255, 0],
            "b layer 1 survives GPU detach"
        );
    }
    clear_scene(renderer, camera);

    // Block-compressed BC1 multi-mip (8x8 -> 4x4 -> 2x2 -> 1x1) and 2-layer
    // BC1 array (4x4 -> 2x2 -> 1x1).
    if renderer
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    {
        {
            let a = Texture::compressed(
                vec![
                    bc1_mip(8, 8, BC1_RED),
                    bc1_mip(4, 4, BC1_RED),
                    bc1_mip(2, 2, BC1_RED),
                    bc1_mip(1, 1, BC1_RED),
                ],
                8,
                8,
                wgpu::TextureFormat::Bc1RgbaUnorm,
            );
            a.set_filters(MinFilter::Nearest, TextureFilter::Nearest);
            let b = a.clone_texture();
            let src_blue = Texture::compressed(
                vec![bc1_mip(4, 4, BC1_BLUE)],
                4,
                4,
                wgpu::TextureFormat::Bc1RgbaUnorm,
            );

            let scene = Scene::new();
            let mut m1 = MeshBasicNodeMaterial::new();
            m1.color_node = Some(texture(&a));
            let mut m2 = MeshBasicNodeMaterial::new();
            m2.color_node = Some(texture(&b));
            scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
            scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

            renderer.render(&scene, &mut *camera);
            assert_eq!(renderer.info().build.textures_uploaded, 1);
            assert!(same_gpu(&a, &b));

            renderer.copy_texture_to_texture(&src_blue, &b, None, None);

            renderer.render(&scene, &mut *camera);
            assert!(!same_gpu(&a, &b));
            assert_eq!(pixel(renderer, 8, 16), [255, 0, 0], "BC1 a stays RED");
            assert_eq!(pixel(renderer, 20, 20), [0, 0, 255], "BC1 b copied BLUE");
            assert_eq!(pixel(renderer, 28, 12), [255, 0, 0], "BC1 b uncopied RED");
        }
        clear_scene(renderer, camera);

        let src_blue = Texture::compressed(
            vec![bc1_mip(4, 4, BC1_BLUE)],
            4,
            4,
            wgpu::TextureFormat::Bc1RgbaUnorm,
        );

        let layer_mip = |w: u32, h: u32| {
            let blocks = (w.div_ceil(4) * h.div_ceil(4)) as usize;
            let mut data = BC1_RED.repeat(blocks);
            data.extend_from_slice(&BC1_GREEN.repeat(blocks));
            Image {
                width: w,
                height: h,
                data,
            }
        };
        let arr_a = Texture::compressed_array(
            vec![layer_mip(4, 4), layer_mip(2, 2), layer_mip(1, 1)],
            4,
            4,
            2,
            wgpu::TextureFormat::Bc1RgbaUnorm,
        );
        let arr_b = arr_a.clone_texture();

        let scene = Scene::new();
        for (tex, layer, (x, y)) in [
            (&arr_a, 0.0, (-0.5, 0.5)),
            (&arr_a, 1.0, (0.5, 0.5)),
            (&arr_b, 0.0, (-0.5, -0.5)),
            (&arr_b, 1.0, (0.5, -0.5)),
        ] {
            let mut mat = MeshBasicNodeMaterial::new();
            mat.color_node = Some(texture_array(tex, uv(), float(layer)));
            scene.add(&quad_mesh(mat, x, y, 1.0));
        }

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert!(same_gpu(&arr_a, &arr_b));

        renderer.copy_texture_to_texture(&src_blue, &arr_b, None, None);
        renderer.render(&scene, &mut *camera);
        assert!(!same_gpu(&arr_a, &arr_b));
        assert_eq!(pixel(renderer, 8, 8), [255, 0, 0], "BC1 array a layer 0");
        assert_eq!(pixel(renderer, 24, 8), [0, 255, 0], "BC1 array a layer 1");
        assert_eq!(pixel(renderer, 8, 24), [0, 0, 255], "BC1 array b layer 0");
        assert_eq!(pixel(renderer, 24, 24), [0, 255, 0], "BC1 array b layer 1");
    }
}

/// Splitting after sharing, rejoining, `set_needs_update()` re-uploading in
/// place, `set_mipmaps` waiting for `set_needs_update()`, and
/// `set_data` splitting then updating in place.
fn split_rejoin_needs_update_and_set_data(
    renderer: &mut Renderer,
    camera: &mut OrthographicCamera,
) {
    // Shared `set_needs_update()`, splitting on `flip_y`, and rejoining.
    {
        let orig = Texture::new(4, 4, Some(quadrant_rgba()));
        orig.set_mag_filter(TextureFilter::Nearest);
        orig.set_min_filter(MinFilter::Nearest);
        let clone = orig.clone_texture();

        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&orig));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&clone));
        let left = quad_mesh(m1, -0.5, 0.0, 1.0);
        let right = quad_mesh(m2, 0.5, 0.0, 1.0);
        let scene = Scene::new();
        scene.add(&left);
        scene.add(&right);

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert_eq!(renderer.info().memory.textures, 1);
        assert!(same_gpu(&orig, &clone));

        // `orig` changes `flip_y` without `set_needs_update()`, while `clone`
        // calls `set_needs_update()`: `clone` re-uploads the shared GPU texture
        // in place with `clone`'s unchanged key (1 upload, still shared,
        // neither flipped).
        orig.set_flip_y(false);
        clone.set_needs_update();
        renderer.render(&scene, &mut *camera);
        assert_eq!(
            renderer.info().build.textures_uploaded,
            1,
            "set_needs_update() with unchanged key must still re-upload"
        );
        assert_eq!(renderer.info().memory.textures, 1);
        assert!(same_gpu(&orig, &clone));
        assert_eq!(pixel(renderer, 4, 10), [255, 0, 0]);
        assert_eq!(pixel(renderer, 20, 10), [255, 0, 0]);

        // Now `orig` calls `set_needs_update()`: splits onto its own unflipped upload.
        orig.set_needs_update();
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert_eq!(renderer.info().memory.textures, 2);
        assert!(!same_gpu(&orig, &clone));
        assert_eq!(pixel(renderer, 4, 10), [0, 0, 255]);
        assert_eq!(pixel(renderer, 20, 10), [255, 0, 0]);

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.total(), 0);

        // `clone` switches to `flip_y = false` too: rejoins `orig`'s upload
        // with 0 uploads and drops the old unreferenced upload immediately.
        clone.set_flip_y(false);
        clone.set_needs_update();
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 0);
        assert_eq!(renderer.info().memory.textures, 1);
        assert!(same_gpu(&orig, &clone));
        assert_eq!(pixel(renderer, 20, 10), [0, 0, 255]);

        // Drop `orig`: `clone` keeps the shared upload alive.
        set_color_node(&left, None);
        drop(orig);
        renderer.render(&scene, &mut *camera);
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().memory.textures, 1);
        assert_eq!(pixel(renderer, 20, 10), [0, 0, 255]);
    }
    clear_scene(renderer, camera);

    // `set_mipmaps` waits for `set_needs_update()` (both shared and unshared),
    // and `set_data` splits when shared then rewrites in place when unshared.
    {
        let orig = solid_texture(RED);
        let clone = orig.clone_texture();

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&orig));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&clone));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert_eq!(renderer.info().memory.textures, 1);

        clone.set_mipmaps(solid_mipmaps(BLUE));
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 0);
        assert_eq!(pixel(renderer, 24, 16), [255, 0, 0]);

        clone.set_needs_update();
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert_eq!(renderer.info().memory.textures, 2);
        assert!(!same_gpu(&orig, &clone));
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);
        assert_eq!(pixel(renderer, 24, 16), [0, 0, 255]);

        // Unshared `orig` also waits for `set_needs_update()` after `set_mipmaps`.
        orig.set_mipmaps(solid_mipmaps(GREEN));
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 0);
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);

        orig.set_needs_update();
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert_eq!(pixel(renderer, 8, 16), [0, 255, 0]);
    }
    clear_scene(renderer, camera);

    {
        let orig = solid_texture(RED);
        let clone = orig.clone_texture();

        let scene = Scene::new();
        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&orig));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&clone));
        scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
        scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

        renderer.render(&scene, &mut *camera);
        clone.set_data(BLUE.repeat(16));
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert_eq!(renderer.info().memory.textures, 2);
        assert!(!same_gpu(&orig, &clone));
        assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);
        assert_eq!(pixel(renderer, 24, 16), [0, 0, 255]);

        let before = clone.with_gpu(|g| g.clone());
        clone.set_data(GREEN.repeat(16));
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().build.textures_uploaded, 1);
        assert_eq!(renderer.info().memory.textures, 2);
        assert!(clone.with_gpu(|g| g == &before));
        assert_eq!(pixel(renderer, 24, 16), [0, 255, 0]);
    }
}

/// Storage textures: kernel output survives unflagged setting changes,
/// `set_data()` uploads into an in-use storage texture, and storage
/// textures never enter the sharing map or share across clones.
fn storage_texture_set_data_and_clones(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let storage = Texture::storage(4, 4);
    let pos_x = instance_index().modulo(uint(4));
    let pos_y = instance_index().div(uint(4));
    let index_uv = vec2_join(vec![pos_x, pos_y]);
    let store = texture_store(
        &storage_texture(&storage),
        index_uv,
        vec4_join(vec![float(0.0), float(1.0), float(0.0), float(1.0)]),
    );
    let kernel = ComputeFlow::new(vec![store], 16);
    renderer.compute(&kernel).unwrap();

    let scene = Scene::new();
    let mut mat = MeshBasicNodeMaterial::new();
    mat.color_node = Some(texture(&storage));
    scene.add(&quad_mesh(mat, -0.5, 0.0, 1.0));

    renderer.render(&scene, &mut *camera);
    let before = storage.with_gpu(|g| g.clone());
    assert_eq!(pixel(renderer, 8, 16), [0, 255, 0], "kernel output");
    assert_eq!(renderer.texture_cache_lens(), (1, 0), "not on sharing map");

    storage.set_generate_mipmaps(false);
    renderer.render(&scene, &mut *camera);
    assert!(storage.with_gpu(|g| g == &before));
    assert_eq!(pixel(renderer, 8, 16), [0, 255, 0]);

    storage.set_premultiply_alpha(true);
    renderer.render(&scene, &mut *camera);
    assert!(storage.with_gpu(|g| g == &before));
    assert_eq!(pixel(renderer, 8, 16), [0, 255, 0]);

    // `set_data()` on an in-use storage texture uploads into it and
    // keeps it off the sharing map (a second `set_data()` with unchanged
    // descriptor rewrites the same GPU texture in place).
    storage.set_data(RED.repeat(16));
    renderer.render(&scene, &mut *camera);
    assert_eq!(renderer.info().build.textures_uploaded, 1);
    assert_eq!(pixel(renderer, 8, 16), [255, 0, 0], "set_data uploaded");
    assert_eq!(renderer.texture_cache_lens(), (1, 0), "still off map");

    let after_red = storage.with_gpu(|g| g.clone());
    storage.set_data(BLUE.repeat(16));
    renderer.render(&scene, &mut *camera);
    assert_eq!(renderer.info().build.textures_uploaded, 1);
    assert!(storage.with_gpu(|g| g == &after_red));
    assert_eq!(
        pixel(renderer, 8, 16),
        [0, 0, 255],
        "second set_data in place"
    );
    assert_eq!(renderer.texture_cache_lens(), (1, 0), "still off map");

    // Storage clones never share a GPU texture.
    let s2 = storage.clone_texture();
    let mut m2 = MeshBasicNodeMaterial::new();
    m2.color_node = Some(texture(&s2));
    scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));
    renderer.render(&scene, &mut *camera);
    assert_eq!(renderer.info().memory.textures, 2);
    assert_eq!(renderer.texture_cache_lens(), (2, 0));
    assert!(!same_gpu(&storage, &s2));
}

/// Dropping the original while a clone lives, and the reverse: nothing frees
/// early and the sweep prunes both `textures_2d` and `texture_2d_uploads`.
fn drop_order_and_sweep_prunes_map(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    for drop_original_first in [true, false] {
        let orig = solid_texture(GREEN);
        let clone = orig.clone_texture();

        let mut m1 = MeshBasicNodeMaterial::new();
        m1.color_node = Some(texture(&orig));
        let mut m2 = MeshBasicNodeMaterial::new();
        m2.color_node = Some(texture(&clone));
        let left = quad_mesh(m1, -0.5, 0.0, 1.0);
        let right = quad_mesh(m2, 0.5, 0.0, 1.0);
        let scene = Scene::new();
        scene.add(&left);
        scene.add(&right);

        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().memory.textures, 1);
        assert_eq!(renderer.texture_cache_lens(), (2, 1));

        let (first_mesh, second_mesh, first_tex, second_tex, surviving_x) = if drop_original_first {
            (&left, &right, orig, clone, 24)
        } else {
            (&right, &left, clone, orig, 8)
        };

        set_color_node(first_mesh, None);
        drop(first_tex);
        renderer.render(&scene, &mut *camera);
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().memory.textures, 1);
        assert_eq!(renderer.texture_cache_lens(), (1, 1));
        assert_eq!(pixel(renderer, surviving_x, 16), [0, 255, 0]);
        assert_eq!(renderer.info().build.total(), 0);

        set_color_node(second_mesh, None);
        drop(second_tex);
        renderer.render(&scene, &mut *camera);
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.info().memory.textures, 0);
        assert_eq!(renderer.texture_cache_lens(), (0, 0));
    }
}

/// A texture resized every frame leaves no entry behind for its old sizes.
fn resizing_does_not_grow_upload_map(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let tex = solid_texture(RED);
    let scene = Scene::new();
    let mut material = MeshBasicNodeMaterial::new();
    material.map = Some(tex.clone());
    scene.add(&quad_mesh(material, 0.0, 0.0, 1.0));

    for size in 1..=8u32 {
        tex.set_size(size, size);
        tex.set_data(RED.repeat((size * size) as usize));
        renderer.render(&scene, &mut *camera);
        assert_eq!(renderer.texture_cache_lens(), (1, 1), "size {size}");
    }
}

/// Compressed clones share 1 upload (ignoring `flip_y` on block formats).
fn compressed_clones_share_upload(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    if !renderer
        .features()
        .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
    {
        return;
    }

    let c1 = Texture::compressed(
        vec![bc1_mip(4, 4, BC1_RED)],
        4,
        4,
        wgpu::TextureFormat::Bc1RgbaUnorm,
    );
    let c2 = c1.clone_texture();
    c2.set_wrapping(Wrapping::Repeat, Wrapping::Repeat);
    c2.set_flip_y(true);

    let scene = Scene::new();
    let mut m1 = MeshBasicNodeMaterial::new();
    m1.color_node = Some(texture(&c1));
    let mut m2 = MeshBasicNodeMaterial::new();
    m2.color_node = Some(texture(&c2));
    scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
    scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

    renderer.render(&scene, &mut *camera);
    assert_eq!(renderer.info().build.textures_uploaded, 1);
    assert_eq!(renderer.info().memory.textures, 1);
    assert!(same_gpu(&c1, &c2));
    assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);
    assert_eq!(pixel(renderer, 24, 16), [255, 0, 0]);
}

/// Rewriting an unshared upload in place must update `upload.key` to the new key so
/// a subsequent in-place rewrite unpublishes the intermediate key instead of
/// leaking it or aliasing a clone taken at that key.
fn rewriting_in_place_moves_the_key(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let a = solid_texture(RED);
    let scene = Scene::new();
    let mut m1 = MeshBasicNodeMaterial::new();
    m1.color_node = Some(texture(&a));
    scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));

    renderer.render(&scene, &mut *camera);
    assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);

    // Rule (2) rewrites `a`'s upload in place to BLUE and must move `upload.key`.
    a.set_data(BLUE.repeat(16));
    renderer.render(&scene, &mut *camera);
    assert_eq!(pixel(renderer, 8, 16), [0, 0, 255]);
    assert_eq!(renderer.texture_cache_lens(), (1, 1));

    // Clone `b` captures BLUE's content id before `a` moves on to GREEN.
    let b = a.clone_texture();
    a.set_data(GREEN.repeat(16));

    let mut m2 = MeshBasicNodeMaterial::new();
    m2.color_node = Some(texture(&b));
    scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

    renderer.render(&scene, &mut *camera);
    assert!(!same_gpu(&a, &b));
    assert_eq!(renderer.texture_cache_lens(), (2, 2));
    assert_eq!(pixel(renderer, 8, 16), [0, 255, 0], "a must draw GREEN");
    assert_eq!(pixel(renderer, 24, 16), [0, 0, 255], "b must draw BLUE");
}

/// Detaching a shared copy destination must not
/// publish the detached upload under the old key.
fn detached_copy_destination_is_not_shared(
    renderer: &mut Renderer,
    camera: &mut OrthographicCamera,
) {
    let a = solid_texture(RED);
    let b = a.clone_texture();
    let blue = solid_texture(BLUE);

    let scene = Scene::new();
    let mut m1 = MeshBasicNodeMaterial::new();
    m1.color_node = Some(texture(&a));
    let mut m2 = MeshBasicNodeMaterial::new();
    m2.color_node = Some(texture(&b));
    scene.add(&quad_mesh(m1, -0.5, 0.5, 1.0));
    scene.add(&quad_mesh(m2, 0.5, 0.5, 1.0));

    renderer.render(&scene, &mut *camera);
    assert!(same_gpu(&a, &b));

    renderer.copy_texture_to_texture(&blue, &b, None, None);

    // A new clone `c` of `a` must hit `a`'s RED upload, not `b`'s BLUE copy.
    let c = a.clone_texture();
    let mut m3 = MeshBasicNodeMaterial::new();
    m3.color_node = Some(texture(&c));
    scene.add(&quad_mesh(m3, 0.0, -0.5, 1.0));

    renderer.render(&scene, &mut *camera);
    assert_eq!(renderer.info().build.textures_uploaded, 0);
    assert!(same_gpu(&a, &c));
    assert!(!same_gpu(&b, &c));
    assert_eq!(pixel(renderer, 8, 8), [255, 0, 0], "a stays RED");
    assert_eq!(pixel(renderer, 24, 8), [0, 0, 255], "b shows BLUE copy");
    assert_eq!(pixel(renderer, 16, 24), [255, 0, 0], "c shares a's RED");
}

/// `EnvMapCdfGenerator`'s in-place `install()` must
/// bump `content_id` so a clone of the previous map does not alias the updated
/// environment.
fn env_map_install_gets_a_new_content_id(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
    let mut gen = EnvMapCdfGenerator::new();
    gen.update_map_only(&solid_texture(RED));
    let map = gen.map().unwrap().clone();
    let snapshot = map.clone_texture();

    let scene = Scene::new();
    let mut m1 = MeshBasicNodeMaterial::new();
    m1.color_node = Some(texture(&map));
    let mut m2 = MeshBasicNodeMaterial::new();
    m2.color_node = Some(texture(&snapshot));
    scene.add(&quad_mesh(m1, -0.5, 0.0, 1.0));
    scene.add(&quad_mesh(m2, 0.5, 0.0, 1.0));

    renderer.render(&scene, &mut *camera);
    assert!(same_gpu(&map, &snapshot));
    assert_eq!(pixel(renderer, 8, 16), [255, 0, 0]);
    assert_eq!(pixel(renderer, 24, 16), [255, 0, 0]);

    // Same size & format hits `install()`'s in-place update path.
    gen.update_map_only(&solid_texture(BLUE));
    renderer.render(&scene, &mut *camera);
    assert!(!same_gpu(&map, &snapshot));
    assert_eq!(pixel(renderer, 8, 16), [0, 0, 255], "map updated to BLUE");
    assert_eq!(
        pixel(renderer, 24, 16),
        [255, 0, 0],
        "snapshot must stay RED"
    );
}
