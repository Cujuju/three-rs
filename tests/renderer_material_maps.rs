//! GPU readback tests for the material maps of issue #80: light map, the
//! three `combine` modes with a specular map, displacement (in the draw and in
//! the shadow pass), matcap and dispersion. The generated code is compared
//! with three.js' in `nodes_material_maps_wgsl`; these check that it binds,
//! validates and reaches the pixels, and what updates without a rebuild.
//!
//! One `#[test]`: each case builds its own device, and cargo runs test
//! functions inside a binary concurrently.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use three_rs::geometries::{plane_geometry, sphere_geometry};
use three_rs::materials::{Combine, Side};
use three_rs::nodes::display::oit_pass;

use three_rs::nodes::tsl::{float, position_local, vec3, vec4};
use three_rs::textures::{CubeTexture, Image, MinFilter, Texture, TextureFilter};
use three_rs::{
    BufferGeometry, Color, DirectionalLight, Mesh, MeshBasicNodeMaterial, MeshMatcapNodeMaterial,
    ObjectRef, OrthographicCamera, PerspectiveCamera, RenderPipeline, Renderer, RendererParameters,
    Scene, ToneMapping, Vector3,
};

const SIZE: u32 = 64;
const HALF_EXTENT: f64 = 2.0;
const CAMERA_Z: f64 = 5.0;
/// Maximum sRGB rounding difference per channel, out of 255.
const TOLERANCE: u8 = 2;

fn renderer() -> Renderer {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE as f64, SIZE as f64);
    renderer.tone_mapping = ToneMapping::None;
    renderer
}

fn camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(
        -HALF_EXTENT,
        HALF_EXTENT,
        HALF_EXTENT,
        -HALF_EXTENT,
        0.1,
        20.0,
    );
    camera.node.borrow_mut().position.set(0.0, 0.0, CAMERA_Z);
    camera.look_at(&Vector3::ZERO);
    camera
}

fn plane(size: f64, material: MeshBasicNodeMaterial) -> ObjectRef {
    Mesh::new(Rc::new(plane_geometry(size, size, 1, 1)), material)
}

/// A linear texture of one colour.
fn solid(rgba: [u8; 4]) -> Texture {
    let texture = Texture::data_rgba8(2, 2, rgba.repeat(4));
    texture.set_min_filter(MinFilter::Linear);
    texture.set_mag_filter(TextureFilter::Linear);
    texture
}

fn solid_cube(rgba: [u8; 4]) -> CubeTexture {
    CubeTexture::new(vec![Image::rgba8(4, 4, rgba.repeat(16)); 6])
}

fn srgb(linear: f64) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// The canvas pixel at world `(x, y)`.
fn pixel(pixels: &[u8], x: f64, y: f64) -> [u8; 3] {
    let at = |v: f64| ((v + HALF_EXTENT) / (2.0 * HALF_EXTENT) * SIZE as f64) as usize;
    let i = (at(-y) * SIZE as usize + at(x)) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn render(renderer: &mut Renderer, scene: &Scene) -> Vec<u8> {
    renderer.render(scene, &mut camera());
    renderer.read_canvas_pixels().unwrap().2
}

#[track_caller]
fn assert_linear(got: [u8; 3], want: [f64; 3], label: &str) {
    let want = want.map(srgb);
    assert!(
        (0..3).all(|c| got[c].abs_diff(want[c]) <= TOLERANCE),
        "{label}: got {got:?}, want {want:?}"
    );
}

/// Edit the mesh' material without `set_needs_update()`.
fn edit(mesh: &ObjectRef, f: impl FnOnce(&mut MeshBasicNodeMaterial)) {
    f(mesh.borrow_mut().payload.material_mut().unwrap());
}

#[track_caller]
fn assert_uniform_only(renderer: &Renderer, label: &str) {
    let build = &renderer.info().build;
    assert_eq!(
        (build.programs_compiled, build.pipelines_built),
        (0, 0),
        "{label}: {build:?}"
    );
}

fn light_map_scales_basic_colour() {
    let mut renderer = renderer();
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::new(1.0, 0.5, 0.25);
    material.light_map = Some(solid([128, 128, 128, 255]));
    let mesh = plane(4.0, material);
    let scene = Scene::new();
    scene.add(&mesh);

    // `lightMap * lightMapIntensity * RECIPROCAL_PI * diffuseColor`.
    for intensity in [1.0, 3.0] {
        edit(&mesh, |m| m.light_map_intensity = intensity);
        let pixels = render(&mut renderer, &scene);
        let light = 128.0 / 255.0 * intensity / PI;
        assert_linear(
            pixel(&pixels, 0.0, 0.0),
            [light, light * 0.5, light * 0.25],
            &format!("light map at intensity {intensity}"),
        );
    }
    assert_uniform_only(&renderer, "light_map_intensity");
}

/// The same irradiance through the physical lighting model.
fn light_map_lights_standard() {
    let mut material = MeshBasicNodeMaterial::standard(Color::new(1.0, 0.5, 0.25), 1.0, 0.0);
    material.light_map = Some(solid([128, 128, 128, 255]));
    material.light_map_intensity = 3.0;
    let scene = Scene::new();
    scene.add(&plane(4.0, material));
    let pixels = render(&mut renderer(), &scene);
    let light = 128.0 / 255.0 * 3.0 / PI;
    assert_linear(
        pixel(&pixels, 0.0, 0.0),
        [light, light * 0.5, light * 0.25],
        "standard light map",
    );
}

/// `renderObject()` copies the object's displacement onto
/// `scene.overrideMaterial`, and puts the override's own back after.
fn override_material_takes_the_objects_displacement() {
    let mut renderer = renderer();
    let beside = |x: f64, material: MeshBasicNodeMaterial| {
        let mesh = plane(1.0, material);
        mesh.borrow_mut().position.set(x, 0.0, 0.0);
        mesh
    };
    // `map * scale` past the camera's distance leaves the frustum.
    let displaced = |mut material: MeshBasicNodeMaterial, scale: f64| {
        material.displacement_map = Some(solid([255, 0, 0, 255]));
        material.displacement_scale = scale;
        material
    };
    let red = MeshBasicNodeMaterial::lambert(Color::new(1.0, 0.0, 0.0));
    let away = beside(-1.0, displaced(red, CAMERA_Z + 1.0));
    let plain = beside(1.0, MeshBasicNodeMaterial::new());

    let mut scene = Scene::new();
    scene.set_background(Color::new(0.0, 0.0, 0.0));
    let mut white = MeshBasicNodeMaterial::new();
    white.color = Color::new(1.0, 1.0, 1.0);
    scene.override_material = Some(displaced(white, CAMERA_Z + 1.0));
    scene.add(&away);
    scene.add(&plain);

    let mut drawn = |label: &str, want: [bool; 2]| {
        let pixels = render(&mut renderer, &scene);
        let got = [-1.0, 1.0].map(|x| pixel(&pixels, x, 0.0) == [255; 3]);
        assert_eq!(got, want, "{label}");
    };
    drawn(
        "displaced out of view, own displacement ignored",
        [false, true],
    );
    drawn("the programs hold for a second frame", [false, true]);
    edit(&away, |m| m.displacement_scale = 0.0);
    drawn("the scale follows the object", [true, true]);
    assert_uniform_only(&renderer, "an overridden object's displacement scale");
}

/// A mesh with no `normal` attribute shades by its faces, shadow included.
fn mesh_without_normals_is_lit_flat() {
    let scene = Scene::new();
    let light = DirectionalLight::new(Color::new(1.0, 1.0, 1.0), PI);
    light.borrow_mut().position.set(0.0, 0.0, 5.0);
    light.borrow_mut().cast_shadow = true;
    scene.add(&light);
    let mesh = Mesh::new(
        plane_without_normals(4.0),
        MeshBasicNodeMaterial::lambert(Color::new(0.5, 0.5, 0.5)),
    );
    mesh.borrow_mut().receive_shadow = true;
    scene.add(&mesh);
    let mut renderer = renderer();
    renderer.shadow_map_enabled = true;
    let pixels = render(&mut renderer, &scene);
    assert_linear(pixel(&pixels, 0.0, 0.0), [0.5; 3], "no normal attribute");
}

/// A plane with a position and a uv.
fn plane_without_normals(size: f64) -> Rc<BufferGeometry> {
    let mut geometry = plane_geometry(size, size, 1, 1);
    geometry.delete_attribute("normal");
    Rc::new(geometry)
}

/// `normalLocal` is `vec3( 0, 1, 0 )` on a geometry without normals, so the
/// map lifts it along +Y.
fn displacement_without_normals_goes_up() {
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::new(1.0, 1.0, 1.0);
    material.displacement_map = Some(solid([255, 0, 0, 255]));
    material.displacement_scale = 1.0;
    let mut scene = Scene::new();
    scene.set_background(Color::new(0.0, 0.0, 0.0));
    scene.add(&Mesh::new(plane_without_normals(1.0), material));
    let pixels = render(&mut renderer(), &scene);
    let lit = [-0.25, 0.25, 0.75, 1.25].map(|y| pixel(&pixels, 0.0, y) == [255; 3]);
    assert_eq!(lit, [false, false, true, true], "raised by one unit");
}

/// Transmission on a `DoubleSide` material draws its back faces first whether
/// or not it is `transparent`, and an override is drawn by both passes.
fn double_sided_transmission_draws_twice() {
    let calls = |transmits: bool, transparent: bool, side: Side, overridden: bool| {
        let mut glass = MeshBasicNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 0.0, 0.0);
        glass.physical_nodes.transmission = transmits.then(|| float(1.0));
        glass.transparent = transparent;
        glass.side = side;
        let mut scene = Scene::new();
        scene.add(&DirectionalLight::new(Color::new(1.0, 1.0, 1.0), 1.0));
        scene.add(&plane(1.0, glass));
        if overridden {
            scene.override_material = Some(MeshBasicNodeMaterial::new());
        }
        let mut renderer = renderer();
        render(&mut renderer, &scene);
        renderer.info().render.calls
    };
    let one = calls(false, false, Side::Double, false);
    assert_eq!(calls(true, false, Side::Front, false), one, "front");
    assert_eq!(calls(true, false, Side::Double, false), one + 1, "opaque");
    assert_eq!(
        calls(true, true, Side::Double, false),
        one + 1,
        "transparent"
    );
    assert_eq!(
        calls(true, false, Side::Double, true),
        one + 1,
        "overridden"
    );
}

/// A source edited every frame does not pile up the override's programs, nor
/// the textures they hold. Each edit builds a program of its own.
fn override_programs_follow_their_sources() {
    /// Frames an unused program is kept, twice over.
    const SETTLED: usize = 10;
    // With `superseded`, each frame's map replaces one that was compiled for
    // the same mesh and never drawn.
    for superseded in [false, true] {
        let mut renderer = renderer();
        let mesh = plane(1.0, MeshBasicNodeMaterial::new());
        let mut scene = Scene::new();
        scene.override_material = Some(MeshBasicNodeMaterial::new());
        scene.add(&mesh);
        let edits = std::cell::Cell::new(0.0);
        let replace_map = || {
            edits.set(edits.get() + 1.0);
            edit(&mesh, |m| {
                m.position_node = Some(position_local().add(vec3(0.0, 0.0, edits.get())));
                m.displacement_map = Some(solid([0, 0, 0, 255]));
                m.set_needs_update();
            });
        };
        let held: Vec<(usize, usize)> = (0..3 * SETTLED)
            .map(|_| {
                if superseded {
                    replace_map();
                    renderer.compile(&scene, &mut camera());
                }
                replace_map();
                render(&mut renderer, &scene);
                (
                    renderer.texture_cache_lens().0,
                    renderer.program_cache_lens().0,
                )
            })
            .collect();
        assert_eq!(held[SETTLED], held[3 * SETTLED - 1], "{held:?}");
    }
}

/// The frame is copied for the first draw that reads it. A transmissive
/// material with a `fragment_node` reads none, so glass in front shows it.
fn glass_shows_a_transmissive_fragment_node() {
    let physical = || {
        let mut material = MeshBasicNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 0.0, 0.0);
        material.physical_nodes.transmission = Some(float(1.0));
        material
    };
    let mut red = physical();
    red.fragment_node = Some(vec4(1.0, 0.0, 0.0, 1.0));
    let far = plane(4.0, red);
    far.borrow_mut().position.set(0.0, 0.0, -1.0);
    let mut scene = Scene::new();
    scene.set_background(Color::new(0.0, 0.0, 0.0));
    scene.add(&DirectionalLight::new(Color::new(1.0, 1.0, 1.0), 0.0));
    scene.add(&far);
    scene.add(&plane(2.0, physical()));
    let pixels = render(&mut renderer(), &scene);
    let [r, g, b] = pixel(&pixels, 0.0, 0.0);
    assert!(
        r > 200 && g < 20 && b < 20,
        "through the glass: {r} {g} {b}"
    );
}

/// `side` picks the back-face normal flip, so it rebuilds the program with no
/// `set_needs_update()`.
fn side_change_flips_the_back_face_normal() {
    let mut renderer = renderer();
    // Shows the view normal's z: 1 facing the camera, 0 facing away.
    let mut material = MeshBasicNodeMaterial::normal();
    material.side = Side::Back;
    let mesh = plane(4.0, material);
    mesh.borrow_mut().set_rotation(0.0, PI, 0.0);
    let scene = Scene::new();
    scene.add(&mesh);
    let back = pixel(&render(&mut renderer, &scene), 0.0, 0.0);
    edit(&mesh, |m| m.side = Side::Double);
    let double = pixel(&render(&mut renderer, &scene), 0.0, 0.0);
    assert_eq!(double, back, "both flip a back face");
    mesh.borrow_mut().set_rotation(0.0, 0.0, 0.0);
    let front = pixel(&render(&mut renderer, &scene), 0.0, 0.0);
    assert_eq!(front, back, "a front face is not flipped");
}

/// The default pass keeps what the accumulation pass leaves: both test the
/// object's own material, not the override.
fn oit_draws_an_overridden_transmissive_object() {
    let mut glass = MeshBasicNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 0.0, 0.0);
    glass.physical_nodes.transmission = Some(float(1.0));
    let mut red = MeshBasicNodeMaterial::new();
    red.color = Color::new(1.0, 0.0, 0.0);
    let mut scene = Scene::new();
    scene.set_background(Color::new(0.0, 0.0, 0.0));
    scene.override_material = Some(red);
    scene.add(&plane(4.0, glass));

    let camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 10.0);
    camera.node.borrow_mut().position.z = 3.0;
    let oit = oit_pass(Rc::new(RefCell::new(scene)), Rc::new(RefCell::new(camera)));
    let mut pipeline = RenderPipeline::new();
    pipeline.output_node = Some(oit.node());
    let mut renderer = renderer();
    pipeline.render(&mut renderer);
    let pixels = renderer.read_canvas_pixels().unwrap().2;
    assert_eq!(pixel(&pixels, 0.0, 0.0), [255, 0, 0]);
}

fn combine_modes_blend_the_env_map() {
    let base = Color::new(0.5, 0.25, 0.125);
    let env = 0.4;
    let specular = 0.5;
    let reflectivity = 0.8;
    let weight = specular * reflectivity;
    let expected = |c: f64, combine: Combine| match combine {
        Combine::Multiply => c + (c * env - c) * weight,
        Combine::Mix => c + (env - c) * weight,
        Combine::Add => c + env * weight,
    };
    let byte = |v: f64| (v * 255.0).round() as u8;
    for combine in [Combine::Multiply, Combine::Mix, Combine::Add] {
        let mut renderer = renderer();
        let mut material = MeshBasicNodeMaterial::new();
        material.color = base;
        material.env_map = Some(solid_cube([byte(env), byte(env), byte(env), 255]));
        // Only the red channel is read.
        material.specular_map = Some(solid([byte(specular), 0, 0, 255]));
        material.reflectivity = reflectivity;
        material.combine = combine;
        let scene = Scene::new();
        scene.add(&plane(4.0, material));
        let pixels = render(&mut renderer, &scene);
        assert_linear(
            pixel(&pixels, 0.0, 0.0),
            [base.r, base.g, base.b].map(|c| expected(c, combine)),
            &format!("{combine:?}"),
        );
    }
}

fn displacement_moves_vertices_along_the_normal() {
    let mut renderer = renderer();
    let mut material = MeshBasicNodeMaterial::new();
    material.color = Color::new(1.0, 1.0, 1.0);
    material.displacement_map = Some(solid([255, 0, 0, 255]));
    material.displacement_scale = 0.0;
    let mesh = plane(4.0, material);
    let mut scene = Scene::new();
    scene.set_background(Color::new(0.0, 0.0, 0.0));
    scene.add(&mesh);

    let mut lit = |scale: f64, bias: f64| {
        edit(&mesh, |m| {
            m.displacement_scale = scale;
            m.displacement_bias = bias;
        });
        let pixels = render(&mut renderer, &scene);
        pixel(&pixels, 0.0, 0.0) == [255; 3]
    };
    // The plane faces the camera: `map * scale + bias` past the camera's
    // distance carries it out of the frustum.
    assert!(lit(0.0, 0.0), "undisplaced");
    assert!(lit(CAMERA_Z - 1.0, 0.0), "in front of the camera");
    assert!(!lit(CAMERA_Z + 1.0, 0.0), "scale past the camera");
    assert!(!lit(0.0, CAMERA_Z + 1.0), "bias past the camera");
    assert!(lit(CAMERA_Z + 1.0, -2.0), "scale and bias add");
    assert_uniform_only(&renderer, "displacement scale and bias");
}

fn displaced_mesh_casts_its_displaced_shadow() {
    let mut renderer = renderer();
    renderer.shadow_map_enabled = true;

    let light = DirectionalLight::new(Color::new(1.0, 1.0, 1.0), 3.0);
    {
        let mut light = light.borrow_mut();
        // 45 degrees: a caster at height `z` shadows `x = -z`.
        light.position.set(5.0, 0.0, 5.0);
        light.cast_shadow = true;
        let shadow = light.light_mut().unwrap().shadow.as_mut().unwrap();
        shadow.camera.set_bounds(-4.0, 4.0, 4.0, -4.0);
        shadow.camera.set_near(0.5);
        shadow.camera.set_far(20.0);
        shadow.map_size.set(512.0, 512.0);
    }

    let receiver = plane(
        4.0,
        MeshBasicNodeMaterial::lambert(Color::new(1.0, 1.0, 1.0)),
    );
    receiver.borrow_mut().receive_shadow = true;

    let mut material = MeshBasicNodeMaterial::lambert(Color::new(1.0, 1.0, 1.0));
    material.displacement_map = Some(solid([255, 0, 0, 255]));
    material.displacement_scale = 0.0;
    // The caster is one-sided, so the default back faces would cast nothing.
    material.shadow_side = Some(Side::Front);
    let caster = plane(0.4, material);
    {
        let mut caster = caster.borrow_mut();
        caster.position.set(0.0, 0.0, 0.6);
        caster.cast_shadow = true;
    }

    let scene = Scene::new();
    scene.add(&light);
    scene.add(&receiver);
    scene.add(&caster);

    let mut shadowed = |scale: f64| {
        edit(&caster, |m| m.displacement_scale = scale);
        let pixels = render(&mut renderer, &scene);
        [-0.6, -1.4].map(|x| pixel(&pixels, x, 0.0)[0] < 128)
    };
    assert_eq!(shadowed(0.0), [true, false], "undisplaced");
    assert_eq!(shadowed(0.8), [false, true], "raised by 0.8");
}

fn matcap_shades_without_lights() {
    let scene = Scene::new();
    let mut textured = MeshMatcapNodeMaterial::matcap(Some(solid([51, 102, 204, 255])));
    textured.color = Color::new(1.0, 0.5, 1.0);
    let mesh = plane(4.0, textured);
    scene.add(&mesh);
    let pixels = render(&mut renderer(), &scene);
    assert_linear(pixel(&pixels, 0.0, 0.0), [0.2, 0.2, 0.8], "matcap texture");

    // No matcap: `mix( 0.2, 0.8, matcapUV.y )`, half way on a facing surface
    // and brighter towards the top of a sphere.
    let scene = Scene::new();
    scene.add(&Mesh::new(
        Rc::new(sphere_geometry(1.5, 64, 32)),
        MeshMatcapNodeMaterial::matcap(None),
    ));
    let pixels = render(&mut renderer(), &scene);
    let [bottom, middle, top] = [-1.2, 0.0, 1.2].map(|y| pixel(&pixels, 0.0, y)[0]);
    assert!(middle.abs_diff(srgb(0.5)) <= 4, "middle {middle}");
    assert!(bottom < middle && middle < top, "{bottom} {middle} {top}");
}

/// The largest difference between a pixel's red and blue channels.
fn colour_fringe(dispersion: f64) -> u8 {
    let mut renderer = renderer();
    let mut scene = Scene::new();
    scene.set_background(Color::new(0.0, 0.0, 0.0));

    // A white half-plane behind the glass gives refraction an edge to split,
    // off the axis, where the ray does bend.
    let mut white = MeshBasicNodeMaterial::new();
    white.color = Color::new(1.0, 1.0, 1.0);
    let backdrop = plane(4.0, white);
    backdrop.borrow_mut().position.set(2.5, 0.0, -2.0);
    scene.add(&backdrop);

    let mut glass = MeshBasicNodeMaterial::physical(Color::new(1.0, 1.0, 1.0), 0.0, 0.0);
    glass.transmission = 1.0;
    glass.ior = 1.5;
    glass.thickness = 2.0;
    glass.dispersion = dispersion;
    // Transmission belongs to the lighting model, which needs a light to run.
    scene.add(&DirectionalLight::new(Color::new(1.0, 1.0, 1.0), 0.0));
    scene.add(&Mesh::new(Rc::new(sphere_geometry(1.5, 64, 32)), glass));

    let pixels = render(&mut renderer, &scene);
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[0].abs_diff(p[2]))
        .max()
        .unwrap()
}

fn dispersion_splits_an_edge_into_colours() {
    let (without, with) = (colour_fringe(0.0), colour_fringe(10.0));
    assert!(without <= TOLERANCE, "no dispersion is grey: {without}");
    assert!(with > 40, "dispersion fringes the edge: {with}");
}

#[test]
fn material_maps_reach_the_pixels() {
    light_map_scales_basic_colour();
    light_map_lights_standard();
    mesh_without_normals_is_lit_flat();
    displacement_without_normals_goes_up();
    double_sided_transmission_draws_twice();
    override_programs_follow_their_sources();
    side_change_flips_the_back_face_normal();
    glass_shows_a_transmissive_fragment_node();
    oit_draws_an_overridden_transmissive_object();
    override_material_takes_the_objects_displacement();
    combine_modes_blend_the_env_map();
    displacement_moves_vertices_along_the_normal();
    displaced_mesh_casts_its_displaced_shadow();
    matcap_shades_without_lights();
    dispersion_splits_an_edge_into_colours();
}
