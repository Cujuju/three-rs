use std::rc::Rc;
use three_rs::core::{ArrayKind, BufferAttribute, InterleavedBuffer};
use three_rs::{BufferGeometry, Renderer};

pub const SPAN: f64 = 6.0;
const CELLS: u32 = 96;
const TILE: u32 = 8;
const VERTICES: usize = CELLS as usize * CELLS as usize * 6;
// WGSL Vertex holds two aligned vec4s.
const STRIDE: usize = 8;

pub struct Mesher {
    pipeline: wgpu::ComputePipeline,
    bindings: wgpu::BindGroup,
    uplift: wgpu::Buffer,
}

impl Mesher {
    pub fn new(renderer: &Renderer) -> (Self, BufferGeometry) {
        let device = renderer.device();
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("island vertices"),
            size: (VERTICES * STRIDE * size_of::<f32>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        let uplift = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("summit uplift"),
            size: size_of::<f32>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("island grid"),
            source: wgpu::ShaderSource::Wgsl(include_str!("mesh.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("island mesher"),
            layout: None,
            module: &shader,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[
                    ("cells", CELLS.into()),
                    ("tile", TILE.into()),
                    ("span", SPAN),
                ],
                ..Default::default()
            },
            cache: None,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("island mesh buffers"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: vertices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: uplift.as_entire_binding(),
                },
            ],
        });
        let data = Rc::new(
            InterleavedBuffer::external(vertices, ArrayKind::F32, STRIDE, VERTICES).unwrap(),
        );
        let mut geometry = BufferGeometry::new();
        geometry.set_attribute(
            "position",
            BufferAttribute::interleaved(data.clone(), 3, 0, false),
        );
        geometry.set_attribute("normal", BufferAttribute::interleaved(data, 3, 4, false));
        (
            Self {
                pipeline,
                bindings,
                uplift,
            },
            geometry,
        )
    }

    pub fn dispatch(&self, renderer: &Renderer, uplift: f32) {
        renderer
            .queue()
            .write_buffer(&self.uplift, 0, bytemuck::bytes_of(&uplift));
        let mut encoder = renderer
            .device()
            .create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bindings, &[]);
            let groups = CELLS.div_ceil(TILE);
            pass.dispatch_workgroups(groups, groups, 1);
        }
        renderer.queue().submit([encoder.finish()]);
    }
}
