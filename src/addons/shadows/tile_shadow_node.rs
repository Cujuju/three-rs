//! Port of `three.js/examples/jsm/tsl/shadows/TileShadowNode.js`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::cameras::RenderCamera;
use crate::core::{ObjectRef, WeakObjectRef};
use crate::lights::{
    DirectionalLight, LightObject, ShadowBaseNode, ShadowCamera, ShadowReferences, ShadowSetup,
};
use crate::math::{Color, Vector2};
use crate::nodes::tsl::{mix, to_var, vec2, vec3_join};
use crate::nodes::{NodeRef, Type};
use crate::textures::{DepthTexture, TextureCompareFunction};

/// The `options` argument of `new TileShadowNode( light, options )`.
///
/// Three's `resolution` is left out: each shadow render resizes the map to the
/// light's `mapSize`. So are `depthType`, which is `UnsignedIntType`, and
/// `debug`, which nothing reads.
#[derive(Clone, Debug)]
pub struct TileShadowParameters {
    /// `options.tilesX`.
    pub tiles_x: usize,
    /// `options.tilesY`.
    pub tiles_y: usize,
}

impl Default for TileShadowParameters {
    fn default() -> Self {
        Self {
            tiles_x: 2,
            tiles_y: 2,
        }
    }
}

/// `new TileShadowNode( light, options )`: a directional light's shadow map
/// split into a grid of maps, each the light's full `mapSize`, held in the
/// layers of one depth array texture and drawn by one render.
///
/// ```no_run
/// # use three_rs::addons::shadows::{TileShadowNode, TileShadowParameters};
/// # use three_rs::{Color, DirectionalLight};
/// let light = DirectionalLight::new(Color::from_hex(0xffffff), 3.0);
/// light.borrow_mut().cast_shadow = true;
/// let tiles = TileShadowNode::new(&light, TileShadowParameters::default());
/// light
///     .borrow_mut()
///     .light_mut()
///     .and_then(|light| light.shadow.as_mut())
///     .unwrap()
///     .shadow_base_node = Some(tiles);
/// ```
///
/// The tiles follow the light's position, target and shadow camera. The rest
/// of its shadow (`bias`, `mapSize`, `filterNode`) is cloned at the first
/// render, except `intensity` and `normalBias`, which are always the light's
/// own.
///
/// # Divergences
///
/// - The tile lights stay out of the scene; see
///   [`CsmShadowNode`](crate::addons::csm::CsmShadowNode).
/// - `renderer.shadowMap.transmitted` does not tint a tiled shadow. Three gives
///   the tiles a colour array texture then; the port has no such attachment.
/// - VSM is read through the PCF filter. Three warns that it is not supported.
pub struct TileShadowNode {
    light: WeakObjectRef,
    tiles_x: usize,
    tiles_y: usize,
    /// `this.shadowMap.depthTexture`.
    depth_texture: DepthTexture,
    /// `this.lights`.
    lights: RefCell<Vec<ObjectRef>>,
}

impl TileShadowNode {
    /// `new TileShadowNode( light, options )`.
    ///
    /// # Panics
    ///
    /// If either tile count is 0, which three reads as its default of 2.
    pub fn new(light: &ObjectRef, parameters: TileShadowParameters) -> Rc<Self> {
        let TileShadowParameters { tiles_x, tiles_y } = parameters;
        assert!(
            tiles_x > 0 && tiles_y > 0,
            "three-rs: a TileShadowNode needs a tile"
        );
        let depth_texture = DepthTexture::new_array((tiles_x * tiles_y) as u32);
        depth_texture.set_compare_function(TextureCompareFunction::Less);
        Rc::new(Self {
            light: light.downgrade(),
            tiles_x,
            tiles_y,
            depth_texture,
            lights: RefCell::default(),
        })
    }

    /// `this.config.tilesX`.
    pub fn tiles_x(&self) -> usize {
        self.tiles_x
    }

    /// `this.config.tilesY`.
    pub fn tiles_y(&self) -> usize {
        self.tiles_y
    }

    /// `this.shadowMap.depthTexture`: a layer per tile, the top row first.
    pub fn depth_texture(&self) -> &DepthTexture {
        &self.depth_texture
    }

    /// `this.lights`: the lights the tiles are rendered from, in layer order.
    /// Empty before the first render.
    pub fn lights(&self) -> Vec<ObjectRef> {
        self.lights.borrow().clone()
    }

    /// `init( builder )`: a light per tile with the owner's shadow cloned.
    fn init(&self, light: &ObjectRef) {
        let template = with_shadow(light, |shadow| shadow.clone());
        *self.lights.borrow_mut() = (0..self.tiles_x * self.tiles_y)
            .map(|_| {
                let mut shadow = template.clone();
                shadow.shadow_node = None;
                // `ShadowBaseNode.updateBefore()` asks the owner's shadow, not
                // the tiles'; `update_before` passes the answer on.
                shadow.auto_update = false;
                let light = DirectionalLight::new(Color::default(), 0.0);
                {
                    let mut object = light.borrow_mut();
                    object.cast_shadow = true;
                    if let Some(light) = object.light_mut() {
                        light.shadow = Some(Box::new(shadow));
                    }
                }
                light
            })
            .collect();
    }
}

/// `tile.x` and `tile.y` of `generateTiles( tilesX, tilesY )`: what part of the
/// shadow camera's width and height tile `index` covers. The first row is the
/// top one.
fn tile(index: usize, tiles_x: usize, tiles_y: usize) -> (Vector2, Vector2) {
    let (x, y) = (index % tiles_x, index / tiles_x);
    let (width, height) = (1.0 / tiles_x as f64, 1.0 / tiles_y as f64);
    let from_bottom = tiles_y - 1 - y;
    (
        Vector2::new(x as f64 * width, (x + 1) as f64 * width),
        Vector2::new(
            from_bottom as f64 * height,
            (from_bottom + 1) as f64 * height,
        ),
    )
}

impl ShadowBaseNode for TileShadowNode {
    fn update_before(&self, camera: &dyn RenderCamera) -> Vec<ObjectRef> {
        let Some(light) = self.light.upgrade() else {
            return Vec::new();
        };
        // The owner's shadow matrix, which `setup()` reads depth through, has the
        // renderer's kind of depth, and so has every camera it draws with.
        let reversed_depth = camera.reversed_depth();
        with_shadow(&light, |shadow| {
            shadow.camera.set_reversed_depth(reversed_depth);
        });
        let is_new = self.lights.borrow().is_empty();
        if is_new {
            self.init(&light);
        }

        // `shadow.needsUpdate || shadow.autoUpdate`: without either, the tiles
        // and the shadow matrix stay as they were last drawn.
        let needs_update = with_shadow(&light, |shadow| {
            std::mem::take(&mut shadow.needs_update) || shadow.auto_update
        });
        if !(needs_update || is_new) {
            return self.lights();
        }

        // `syncLightTransformation()`'s two world positions. The shadow camera
        // reads nothing else of the transform it copies.
        let (position, target_position) = {
            let object = light.borrow();
            let target = object.light().map(LightObject::target_world_position);
            (
                LightObject::world_position(&object.matrix_world),
                target.unwrap_or_default(),
            )
        };

        // The owner renders no map, but `setup()` reads its shadow matrix.
        let (left, right, top, bottom, near, far) = with_shadow(&light, |shadow| {
            shadow.camera.update_projection_matrix();
            shadow.update_matrices(position, target_position);
            let ShadowCamera::Orthographic(camera) = &shadow.camera else {
                panic!("three-rs: a TileShadowNode's light is a directional light");
            };
            (
                camera.left,
                camera.right,
                camera.top,
                camera.bottom,
                camera.near,
                camera.far,
            )
        });
        let (width, height) = (right - left, top - bottom);

        let lights = self.lights.borrow();
        for (i, light) in lights.iter().enumerate() {
            let target = {
                let mut object = light.borrow_mut();
                object.position = position;
                object.update_matrix_world(None);
                object.light().and_then(|light| light.target.clone())
            };
            if let Some(target) = target {
                let mut target = target.borrow_mut();
                target.position = target_position;
                target.update_matrix_world(None);
            }

            let (x, y) = tile(i, self.tiles_x, self.tiles_y);
            with_shadow(light, |shadow| {
                shadow.camera.set_bounds(
                    left + x.x * width,
                    left + x.y * width,
                    bottom + y.y * height,
                    bottom + y.x * height,
                );
                shadow.camera.set_reversed_depth(reversed_depth);
                shadow.camera.set_near(near);
                shadow.camera.set_far(far);
                shadow.camera.update_projection_matrix();
                shadow.update_matrices(position, target_position);
                shadow.needs_update = true;
            });
        }
        lights.clone()
    }

    fn depth_array(&self) -> Option<DepthTexture> {
        Some(self.depth_texture.clone())
    }

    fn setup(
        &self,
        shadow: &ShadowReferences,
        shadows: Vec<ShadowSetup>,
        out: &mut Vec<NodeRef>,
    ) -> NodeRef {
        let (tiles_x, tiles_y) = (self.tiles_x as f64, self.tiles_y as f64);

        // The fragment's position in the full shadow camera gives its tile and
        // the coordinate within it.
        let shadow_coord = shadows[0].setup_shadow_coord(&shadow.shadow_position());

        // tiles start from the top row
        let grid = shadow_coord.xy().mul(vec2(tiles_x, tiles_y));
        let tile = grid
            .floor()
            .clamp(vec2(0.0, 0.0), vec2(tiles_x - 1.0, tiles_y - 1.0));
        let depth_layer = tile.y().mul(tiles_x).add(tile.x()).to(Type::I32);
        let tile_coord = vec3_join(vec![grid.sub(tile), shadow_coord.z()]);

        let shadow_value = shadows[0].setup_shadow_filter(&tile_coord, Some(depth_layer));
        let output = to_var(
            Some("shadowValue"),
            mix(1.0, shadow_value, shadow.intensity()),
        );
        out.push(output.clone());
        output
    }
}

/// Runs `f` on `light.shadow`.
fn with_shadow<R>(light: &ObjectRef, f: impl FnOnce(&mut crate::lights::LightShadow) -> R) -> R {
    let mut object = light.borrow_mut();
    let shadow = object
        .light_mut()
        .and_then(|light| light.shadow.as_mut())
        .expect("three-rs: a TileShadowNode's light has a shadow");
    f(shadow)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `generateTiles( 3, 2 )`.
    #[test]
    fn tiles_start_at_the_top_left() {
        let third = 1.0 / 3.0;
        for (index, x, y) in [
            (0, (0.0, third), (0.5, 1.0)),
            (2, (2.0 * third, 1.0), (0.5, 1.0)),
            (3, (0.0, third), (0.0, 0.5)),
        ] {
            let (tile_x, tile_y) = tile(index, 3, 2);
            assert_eq!((tile_x.x, tile_x.y), x);
            assert_eq!((tile_y.x, tile_y.y), y);
        }
    }

    #[test]
    fn the_tiles_cover_the_shadow_camera() {
        let light = DirectionalLight::new(Color::from_hex(0xffffff), 1.0);
        {
            let mut object = light.borrow_mut();
            object.position.set(0.0, 80.0, 30.0);
            object.update_matrix_world(None);
        }
        with_shadow(&light, |shadow| {
            shadow.camera.set_bounds(-180.0, 180.0, 180.0, -160.0);
            shadow.camera.set_near(1.0);
            shadow.camera.set_far(200.0);
        });
        let node = TileShadowNode::new(&light, TileShadowParameters::default());
        let camera = crate::cameras::PerspectiveCamera::new(45.0, 1.6, 1.0, 1000.0);
        let lights = node.update_before(&camera);
        let bounds: Vec<_> = lights
            .iter()
            .map(|light| {
                with_shadow(light, |shadow| {
                    let ShadowCamera::Orthographic(c) = &shadow.camera else {
                        unreachable!()
                    };
                    assert_eq!((c.near, c.far), (1.0, 200.0));
                    [c.left, c.right, c.top, c.bottom]
                })
            })
            .collect();
        assert_eq!(
            bounds,
            [
                [-180.0, 0.0, 180.0, 10.0],
                [0.0, 180.0, 180.0, 10.0],
                [-180.0, 0.0, 10.0, -160.0],
                [0.0, 180.0, 10.0, -160.0],
            ]
        );
    }
}
