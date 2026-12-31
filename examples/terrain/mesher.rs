use std::rc::Rc;
use three_rs::core::{ArrayKind, BoundingBox, BoundingSphere, BufferAttribute, InterleavedBuffer};
use three_rs::{BufferGeometry, Renderer, Vector3};

pub const SPAN: f64 = 6.0;
pub const SCALE: f64 = 4.0;
pub const SEABED: f32 = -0.5;
const MAX_CELLS: u32 = 64;
const TILE: u32 = 8;
const STRIDE: usize = 4;
const TRIANGLE_PAIR: u32 = 6;
const SLOT: u32 = MAX_CELLS * MAX_CELLS * TRIANGLE_PAIR;

fn allocate(device: &wgpu::Device, count: u32) -> wgpu::Buffer {
    use wgpu::BufferUsages as Usage;
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("packed terrain"),
        size: u64::from(count) * (STRIDE * size_of::<i16>()) as u64,
        usage: Usage::STORAGE | Usage::VERTEX | Usage::COPY_SRC | Usage::COPY_DST,
        mapped_at_creation: false,
    })
}

pub struct Mesher {
    pipeline: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    vertices: wgpu::Buffer,
    pub data: Rc<InterleavedBuffer>,
}

impl Mesher {
    pub fn new(renderer: &Renderer) -> Self {
        let device = renderer.device();
        let vertices = allocate(device, 2 * SLOT);
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("chunk parameters"),
            size: size_of::<[u32; 4]>() as u64,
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
                    ("scale", SCALE),
                    ("tile", TILE.into()),
                    ("span", SPAN),
                    ("seabed", SEABED.into()),
                ],
                ..Default::default()
            },
            cache: None,
        });
        let data = Rc::new(
            InterleavedBuffer::external(
                vertices.clone(),
                ArrayKind::I16,
                STRIDE,
                (2 * SLOT) as usize,
            )
            .unwrap(),
        );
        Self {
            pipeline,
            params,
            vertices,
            data,
        }
    }

    pub fn geometry(&self) -> Rc<BufferGeometry> {
        let mut geometry = BufferGeometry::new();
        for (name, offset) in [("position", 0), ("terrainKey", 2)] {
            geometry.set_attribute(
                name,
                BufferAttribute::interleaved(self.data.clone(), 2, offset, true),
            );
        }
        Rc::new(geometry)
    }

    pub fn grow(&mut self, renderer: &Renderer) {
        let count = self.data.count() * 2;
        let larger = allocate(renderer.device(), count.try_into().unwrap());
        let mut encoder = renderer
            .device()
            .create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&self.vertices, 0, &larger, 0, self.vertices.size());
        renderer.queue().submit([encoder.finish()]);
        self.data
            .set_external_buffer(larger.clone(), count)
            .unwrap();
        self.vertices = larger;
    }

    pub fn dispatch(
        &self,
        renderer: &Renderer,
        geometry: &BufferGeometry,
        east: bool,
        uplift: f32,
        fine: bool,
    ) {
        assert!((SEABED..=3.0).contains(&uplift));
        let cells = if fine { MAX_CELLS } else { MAX_CELLS / 2 };
        let start = if east {
            self.data.count() as u32 - SLOT
        } else {
            0
        };
        let center = if east { SPAN / 4.0 } else { -SPAN / 4.0 };
        let params = [start, cells, (center as f32).to_bits(), uplift.to_bits()];
        renderer
            .queue()
            .write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let bindings = renderer
            .device()
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("island mesh buffers"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.vertices.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.params.as_entire_binding(),
                    },
                ],
            });
        let mut encoder = renderer
            .device()
            .create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bindings, &[]);
            let groups = cells.div_ceil(TILE);
            pass.dispatch_workgroups(groups, groups, 1);
        }
        renderer.queue().submit([encoder.finish()]);
        geometry.set_draw_range(start as usize, (cells * cells * TRIANGLE_PAIR) as usize);
        // Enclose the entire footprint and the shader's seabed-to-peak interval.
        let mut min = Vector3::new(center - SPAN / 4.0, SEABED.into(), -SPAN / 2.0);
        let mut max = Vector3::new(center + SPAN / 4.0, uplift.into(), SPAN / 2.0);
        const PACKING_STEP: f64 = SCALE / i16::MAX as f64;
        min.add_scalar(-PACKING_STEP);
        max.add_scalar(PACKING_STEP);
        let bounds = BoundingBox { min, max };
        let center = bounds.center();
        geometry.set_bounds(Some((
            bounds,
            BoundingSphere {
                center,
                radius: center.distance_to(&max),
            },
        )));
    }
}
