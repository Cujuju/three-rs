//! `envMap` on Basic, Lambert and Phong: what each `combine` and each mapping
//! draws.

use std::rc::Rc;

use three_rs::materials::Combine;
use three_rs::textures::{Image, Mapping};
use three_rs::{
    plane_geometry, AmbientLight, Color, CubeTexture, Mesh, MeshBasicNodeMaterial,
    OrthographicCamera, Renderer, RendererParameters, Scene,
};

const SIZE: u32 = 16;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const YELLOW: [u8; 3] = [255, 255, 0];
const CYAN: [u8; 3] = [0, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];

/// Green towards +z, which the plane reflects, and cyan towards -z, which it
/// refracts the view into.
fn cube(mapping: Mapping) -> CubeTexture {
    let face = |[r, g, b]: [u8; 3]| Image::rgba8(1, 1, vec![r, g, b, 255]);
    let faces = [BLACK, BLACK, BLACK, BLACK, GREEN, CYAN];
    let cube = CubeTexture::new(faces.map(face).to_vec());
    cube.set_mapping(mapping);
    cube
}

/// The middle pixel of a plane of `material` under white ambient light.
fn middle(renderer: &mut Renderer, material: MeshBasicNodeMaterial) -> [u8; 3] {
    let scene = Scene::new();
    // A diffuse surface gives back 1/π of its irradiance.
    scene.add(&AmbientLight::new(
        Color::from_hex(0xffffff),
        std::f64::consts::PI,
    ));
    scene.add(&Mesh::new(
        Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
        material,
    ));
    let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.0, 20.0);
    camera.object.position.z = 10.0;
    camera.update_matrix_world();
    renderer.render(&scene, &mut camera);
    let (width, _, pixels) = renderer.read_canvas_pixels().expect("canvas readback");
    let at = ((SIZE / 2 * width + width / 2) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

#[test]
fn each_combine_blends_on_each_kind() {
    let mut renderer =
        Renderer::new(RendererParameters::default()).expect("a wgpu adapter and device");
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(f64::from(SIZE), f64::from(SIZE));
    let red = Color::from_hex(0xff0000);
    let mut phong = MeshBasicNodeMaterial::phong(red);
    phong.specular = Color::from_hex(0x000000);
    let mut basic = MeshBasicNodeMaterial::new();
    basic.color = red;
    for (kind, base) in [
        ("basic", basic),
        ("lambert", MeshBasicNodeMaterial::lambert(red)),
        ("phong", phong),
    ] {
        for (combine, mapping, want) in [
            (Combine::Multiply, Mapping::CubeReflection, BLACK),
            (Combine::Mix, Mapping::CubeReflection, GREEN),
            (Combine::Add, Mapping::CubeReflection, YELLOW),
            (Combine::Mix, Mapping::CubeRefraction, CYAN),
        ] {
            let mut material = base.clone();
            material.env_map = Some(cube(mapping));
            material.combine = combine;
            let got = middle(&mut renderer, material);
            assert_eq!(got, want, "{kind} {combine:?} {mapping:?}");
        }
        let mut matte = base.clone();
        matte.env_map = Some(cube(Mapping::CubeReflection));
        matte.combine = Combine::Mix;
        matte.reflectivity = 0.0;
        assert_eq!(
            middle(&mut renderer, matte),
            RED,
            "{kind} without reflectivity"
        );
    }
}
