//! One box per cell, addressed in row-major order.
use super::{Chart, HALF, SIZE};
use std::rc::Rc;
use three_rs::core::BufferAttribute;
use three_rs::{box_geometry, Color, InstancedMesh, Matrix4, MeshBasicNodeMaterial, Payload};

const WIDTH: f64 = 0.75;
const PEAK: f64 = 4.;

pub fn build() -> Chart {
    let mut cube = box_geometry(WIDTH, 1., WIDTH, 1, 1, 1);
    // Modulate each instance tint with the same three face shades.
    let shades = cube
        .normal()
        .unwrap()
        .array()
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|normal| {
            let shade = if normal[1] > 0. {
                1.
            } else if normal[0] != 0. {
                0.7
            } else {
                0.45
            };
            [shade; 3]
        })
        .collect();
    cube.set_attribute("color", BufferAttribute::new(shades, 3));
    let mut material = MeshBasicNodeMaterial::new();
    material.vertex_colors = true;
    let bars = InstancedMesh::new(Rc::new(cube), material, SIZE * SIZE);
    let chart = Chart::new(bars);
    update(&chart, 0..SIZE * SIZE, 0.);
    chart
}

pub fn update(chart: &Chart, cells: std::ops::Range<usize>, phase: f64) {
    let mut data = chart.data.borrow_mut();
    let Payload::InstancedMesh(bars) = &mut data.payload else {
        unreachable!()
    };
    for i in cells.clone() {
        let x = (i % SIZE) as f64 + 0.5 - HALF;
        let z = (i / SIZE) as f64 + 0.5 - HALF;
        let intensity = (1. + (x + phase).cos() * (z - phase).sin()) / 2.;
        let height = 0.15 + (PEAK - 0.15) * intensity.powi(2);
        let mut transform = Matrix4::default();
        transform
            .make_scale(1., height, 1.)
            .set_position(x, height / 2., z);
        bars.set_matrix_at(i, &transform);
        let mut color = Color::from_hex(0x3352be);
        color.lerp(&Color::from_hex(0x42eac4), intensity.powi(2));
        bars.set_color_at(i, &color);
    }
    for attr in [&bars.instance_matrix, bars.instance_color.as_ref().unwrap()] {
        attr.add_update_range(cells.start * attr.item_size, cells.len() * attr.item_size);
    }
    bars.compute_bounding_sphere();
}
