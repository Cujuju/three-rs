use super::mesher::SPAN;
use std::rc::Rc;
use three_rs::materials::Side;
use three_rs::nodes::node::SettableValue;
use three_rs::nodes::tsl::{
    attribute, data_array_texture, diffuse_color, mix, output_property, position_geometry,
    position_world, smoothstep, texture_uv, uniform_settable, vec2, vec3, vec3_join, vec4_join,
};
use three_rs::nodes::Type;
use three_rs::textures::{DataArrayTexture, MinFilter};
use three_rs::{
    plane_geometry, Color, Mesh, MeshStandardNodeMaterial, ObjectRef, Renderer, Texture,
};

const WHITE: Color = Color::new(1.0, 1.0, 1.0);
const MASK_SIZE: u32 = 8;
const SAND: [f32; 4] = [0.78, 0.55, 0.28, 0.0];
const MEADOW: [f32; 4] = [0.18, 0.44, 0.12, 0.0];
const ROCK: [f32; 3] = [0.34, 0.26, 0.22];
const UPLAND_LAYER: u32 = 1;

pub struct Ground {
    mask: Texture,
    pub palette: DataArrayTexture,
}

impl Ground {
    pub fn new() -> Self {
        let mask = Texture::new(
            MASK_SIZE,
            MASK_SIZE,
            Some(vec![0; (MASK_SIZE * MASK_SIZE * 4) as usize]),
        );
        mask.set_flip_y(false);
        mask.set_generate_mipmaps(false);
        mask.set_min_filter(MinFilter::Linear);
        let palette = DataArrayTexture::new([SAND, MEADOW].concat(), 1, 1, 2);
        Self { mask, palette }
    }

    pub fn material(&self, snowy: bool) -> MeshStandardNodeMaterial {
        let key = attribute("terrainKey", Type::Vec2);
        let slot = key.y().mul(i16::MAX as f64).round().to_int();
        let band = data_array_texture(&self.palette, vec2(0.5, 0.5), slot);
        let mut material = MeshStandardNodeMaterial::standard(WHITE, 0.92, 0.0);
        material.flat_shading = true;
        material.position_node =
            Some(vec3_join(vec![position_geometry().xy(), key.x()]).mul(super::mesher::SCALE));
        material.color_node = Some(if snowy {
            let point = position_world();
            let uv = point.xz().div(SPAN).add(0.5);
            let patch = texture_uv(&self.mask, uv).x();
            let snow = smoothstep(0.85, 1.45, point.y()).mul(patch);
            mix(band.rgb(), vec3(0.93, 0.96, 1.0), snow)
        } else {
            band.rgb()
        });
        let lit = output_property();
        material.output_node = Some(vec4_join(vec![
            mix(lit.rgb(), diffuse_color().rgb(), band.a()),
            lit.a(),
        ]));
        // The height field is an open sheet, with no underside to cast from.
        material.shadow_side = Some(Side::Double);
        material
    }

    // The first draw uploads the base maps. Subsequent edits target those allocations.
    pub fn snow_patch(&self, renderer: &Renderer) {
        const PATCH: u32 = MASK_SIZE / 2;
        const START: u32 = (MASK_SIZE - PATCH) / 2;
        self.mask.with_gpu(|gpu| {
            renderer.queue().write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d {
                        x: START,
                        y: START,
                        z: 0,
                    },
                    ..gpu.as_image_copy()
                },
                &[255; (PATCH * PATCH * 4) as usize],
                wgpu::TexelCopyBufferLayout {
                    bytes_per_row: Some(PATCH * 4),
                    ..Default::default()
                },
                wgpu::Extent3d {
                    width: PATCH,
                    height: PATCH,
                    depth_or_array_layers: 1,
                },
            );
        });
    }

    pub fn expose_rock(&self, renderer: &Renderer, unlit_fraction: f32) {
        let [r, g, b] = ROCK;
        let layer = [r, g, b, unlit_fraction];
        self.palette.with_gpu(|gpu| {
            renderer.queue().write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d {
                        z: UPLAND_LAYER,
                        ..Default::default()
                    },
                    ..gpu.as_image_copy()
                },
                bytemuck::bytes_of(&layer),
                Default::default(),
                wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
        });
    }
}

pub fn water() -> (ObjectRef, SettableValue, SettableValue) {
    let (time, clock) = uniform_settable(Type::F32, vec![0.0]);
    let (tint, specular) = uniform_settable(Type::Vec3, vec![1.0; 3]);
    let p = position_world().xz();
    let swell = p.dot(vec2(4.0, 9.0)).sub(time.mul(1.8)).sin();
    let ripple = p.dot(vec2(-7.0, 16.0)).add(time.mul(2.4)).sin();
    let crest = smoothstep(1.1, 1.25, swell.add(ripple.mul(0.55)));
    use three_rs::nodes::display::{linear_depth, viewport_linear_depth};
    let mut material = three_rs::MeshPhysicalNodeMaterial::physical(WHITE, 0.3, 0.0);
    let depth = viewport_linear_depth().sub(linear_depth());
    let shallows = smoothstep(0.0, 0.025, depth);
    material.physical_nodes.specular_color = Some(tint.mul(mix(
        vec3(0.4, 0.7, 0.8),
        vec3(1.0, 1.0, 1.0),
        shallows.clone(),
    )));
    material.opacity_node = Some(shallows.mul(0.6).add(0.25));
    material.color_node = Some(mix(vec3(0.015, 0.24, 0.34), vec3(0.32, 0.78, 0.82), crest));
    material.transparent = true;

    material.depth_write = false;
    material.side = Side::Double;
    let mut surface = plane_geometry(SPAN, SPAN, 1, 1);
    surface.rotate_x(-std::f64::consts::FRAC_PI_2);
    let mesh = Mesh::new(Rc::new(surface), material);
    mesh.borrow_mut().receive_shadow = true;
    (mesh, clock, specular)
}
