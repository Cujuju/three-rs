//! `renderer.copyFramebufferToTexture()` between renders: from the canvas,
//! the internal framebuffer target and a render target, whole and in part.

use std::rc::Rc;

use three_rs::nodes::tsl::{texture_level, texture_uv, uv, vec3s};
use three_rs::nodes::NodeRef;
use three_rs::renderer::RenderTargetOptions;
use three_rs::{
    plane_geometry, Color, ColorSpace, DepthTexture, FramebufferRectangle, Mesh,
    MeshBasicNodeMaterial, OrthographicCamera, RenderTarget, Renderer, RendererParameters, Scene,
    Texture, Vector2,
};

const SIZE: u32 = 16;
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];

/// Quads two units wide, each `( colour, x, y )`; the camera sees `[ -1, 1 ]²`.
fn quads(quads: &[([u8; 3], f64, f64)]) -> Scene {
    let scene = Scene::new();
    for &([r, g, b], x, y) in quads {
        let mut material = MeshBasicNodeMaterial::new();
        material.color = Color::new(
            f64::from(r) / 255.0,
            f64::from(g) / 255.0,
            f64::from(b) / 255.0,
        );
        material.depth_test = false;
        let mesh = Mesh::new(Rc::new(plane_geometry(2.0, 2.0, 1, 1)), material);
        mesh.borrow_mut().position.set(x, y, 0.0);
        scene.add(&mesh);
    }
    scene
}

struct Rig {
    renderer: Renderer,
    camera: OrthographicCamera,
}

impl Rig {
    fn new() -> Self {
        let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
        camera.object.position.z = 5.0;
        camera.update_matrix_world();
        let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
        renderer.set_size(f64::from(SIZE), f64::from(SIZE));
        Self { renderer, camera }
    }

    fn render(&mut self, scene: &Scene) {
        self.renderer.render(scene, &mut self.camera);
    }

    /// The four quadrants of `color` drawn over a target: top left, top
    /// right, bottom left, bottom right.
    fn quadrants(&mut self, color: NodeRef) -> [[u8; 3]; 4] {
        let mut material = MeshBasicNodeMaterial::new();
        material.color_node = Some(color);
        let scene = Scene::new();
        scene.add(&Mesh::new(
            Rc::new(plane_geometry(2.0, 2.0, 1, 1)),
            material,
        ));
        let target = RenderTarget::new(4, 4);
        let previous = self.renderer.render_target();
        self.renderer.set_render_target(Some(target.clone()));
        self.render(&scene);
        self.renderer.set_render_target(previous);
        let (width, _, pixels) = self.renderer.read_target_pixels(&target).unwrap();
        [(0, 0), (3, 0), (0, 3), (3, 3)].map(|(x, y)| {
            let at = ((y * width + x) * 4) as usize;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
    }
}

fn origin(x: f64, y: f64) -> Option<FramebufferRectangle> {
    Some(FramebufferRectangle::Origin(Vector2::new(x, y)))
}

/// Red everywhere but the top-right quadrant, which is green.
fn corner() -> Scene {
    quads(&[(RED, 0.0, 0.0), (GREEN, 1.0, 1.0)])
}

/// How a copied texture reads: the framebuffer's top row is the texture's.
fn sample(texture: &Texture) -> NodeRef {
    texture_uv(texture, uv().flip_y())
}

#[test]
fn every_framebuffer_can_be_copied() {
    let mut rig = Rig::new();
    let target = RenderTarget::new(SIZE, SIZE);
    for (color_space, render_target) in [
        (ColorSpace::Srgb, None),
        (ColorSpace::LinearSrgb, None),
        (ColorSpace::Srgb, Some(target)),
    ] {
        rig.renderer.set_output_color_space(color_space);
        rig.renderer.set_render_target(render_target);
        rig.render(&corner());

        let whole = Texture::framebuffer(SIZE, SIZE);
        rig.renderer
            .copy_framebuffer_to_texture(&whole, None)
            .unwrap();
        assert_eq!(rig.quadrants(sample(&whole)), [RED, GREEN, RED, RED]);

        let part = Texture::framebuffer(SIZE / 2, SIZE / 2);
        rig.renderer
            .copy_framebuffer_to_texture(&part, origin(8.7, 0.0))
            .unwrap();
        assert_eq!(rig.quadrants(sample(&part)), [GREEN; 4]);
        rig.renderer
            .copy_framebuffer_to_texture(&part, origin(4.0, 4.0))
            .unwrap();
        assert_eq!(rig.quadrants(sample(&part)), [RED, GREEN, RED, RED]);

        let error = rig
            .renderer
            .copy_framebuffer_to_texture(&part, origin(9.0, 0.0))
            .unwrap_err();
        assert!(error.to_string().contains("not inside"), "{error}");
        assert_eq!(rig.quadrants(sample(&part)), [RED, GREEN, RED, RED]);
    }
}

#[test]
fn a_mip_chain_follows_the_copy() {
    let mut rig = Rig::new();
    let texture = Texture::framebuffer(SIZE, SIZE);
    texture.set_generate_mipmaps(true);
    texture.set_min_filter(three_rs::MinFilter::LinearMipmapLinear);
    texture.set_mag_filter(three_rs::TextureFilter::Linear);
    let last_level = three_rs::nodes::tsl::float(4.0);
    for color in [RED, GREEN] {
        rig.render(&quads(&[(color, 0.0, 0.0)]));
        rig.renderer
            .copy_framebuffer_to_texture(&texture, None)
            .unwrap();
        let read = texture_level(&texture, uv(), last_level.clone());
        assert_eq!(rig.quadrants(read), [color; 4]);
    }
}

#[test]
fn a_depth_buffer_is_copied_whole() {
    let mut rig = Rig::new();
    depth_copy(&mut rig, Some(RenderTarget::new(SIZE, SIZE)));
    // The canvas' own, with a stencil.
    let mut parameters = RendererParameters::default();
    parameters.stencil = true;
    rig.renderer = Renderer::new(parameters).unwrap();
    rig.renderer.set_size(f64::from(SIZE), f64::from(SIZE));
    depth_copy(&mut rig, None);
    rig.renderer.set_output_color_space(ColorSpace::LinearSrgb);
    depth_copy(&mut rig, None);
}

fn depth_copy(rig: &mut Rig, target: Option<RenderTarget>) {
    let stencil = target.is_none();
    rig.renderer.set_render_target(target);
    // The right half stays at the far plane, a depth of 1.
    rig.render(&quads(&[(RED, -1.0, 0.0)]));

    let depth = DepthTexture::new();
    rig.renderer
        .copy_framebuffer_to_depth_texture(&depth)
        .unwrap();
    let read = three_rs::nodes::tsl::depth_texture_sample(&depth, uv());
    let [left, right, ..] = rig.quadrants(vec3s(1.0).mul(read));
    assert_eq!(right, [255; 3]);
    assert!((120..135).contains(&left[0]), "{left:?}");

    if stencil {
        return;
    }
    // The copy can be another target's depth attachment.
    let attached = RenderTarget::new(SIZE, SIZE);
    attached.set_depth_texture(depth.clone());
    rig.renderer.set_render_target(Some(attached.clone()));
    rig.render(&quads(&[(GREEN, 0.0, 0.0)]));
    let read = texture_uv(&attached.texture(), uv());
    assert_eq!(rig.quadrants(read), [GREEN; 4]);

    let mut options = RenderTargetOptions::default();
    options.depth_buffer = false;
    let flat = RenderTarget::new_with_options(SIZE, SIZE, options).unwrap();
    rig.renderer.set_render_target(Some(flat));
    let error = rig
        .renderer
        .copy_framebuffer_to_depth_texture(&depth)
        .unwrap_err();
    assert!(error.to_string().contains("no depth buffer"), "{error}");
}
