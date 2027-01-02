//! `MarchingCubes.update()` between frames: the surface grows, shrinks and
//! vanishes, and each frame shows it as a fresh `MarchingCubes` would.

use three_rs::addons::objects::MarchingCubes;
use three_rs::{
    Color, MeshBasicNodeMaterial, OrthographicCamera, Renderer, RendererParameters, Scene,
};

const SIZE: usize = 64;
const SUBTRACT: f64 = 12.0;

struct Stage {
    renderer: Renderer,
    scene: Scene,
    camera: OrthographicCamera,
    cubes: MarchingCubes,
}

impl Stage {
    fn new() -> Self {
        let mut renderer = Renderer::new(RendererParameters::default()).expect("a GPU adapter");
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(SIZE as f64, SIZE as f64);
        let mut material = MeshBasicNodeMaterial::new();
        material.vertex_colors = true;
        let cubes = MarchingCubes::new(24, material, true, true, 5000);
        let scene = Scene::new();
        scene.add(&cubes.node);
        let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 10.0);
        camera.object.position.set(0.0, 0.0, 5.0);
        Self {
            renderer,
            scene,
            camera,
            cubes,
        }
    }

    /// A frame of one ball of this strength, or of none.
    fn frame(&mut self, strength: f64) -> Vec<u8> {
        let red = Color::new(1.0, 0.0, 0.0);
        self.cubes.reset();
        self.cubes
            .add_ball(0.5, 0.5, 0.5, strength, SUBTRACT, Some(&red));
        self.cubes.update();
        self.renderer.render(&self.scene, &mut self.camera);
        self.renderer.read_canvas_pixels().unwrap().2
    }
}

fn red_pixels(frame: &[u8]) -> usize {
    frame.as_chunks::<4>().0.iter().filter(|p| p[0] > 0).count()
}

#[test]
fn each_frame_shows_the_surface_as_updated() {
    let mut stage = Stage::new();
    let (none, small, large) = (0.0, 1.0, 4.0);

    assert_eq!(red_pixels(&stage.frame(none)), 0, "no surface yet");
    let small_frame = stage.frame(small);
    let large_frame = stage.frame(large);
    assert!(red_pixels(&small_frame) > 0);
    assert!(red_pixels(&large_frame) > red_pixels(&small_frame));
    assert!(large_frame == Stage::new().frame(large), "grown");
    assert!(stage.frame(small) == small_frame, "shrunk again");
    assert_eq!(red_pixels(&stage.frame(none)), 0, "vanished");
}
