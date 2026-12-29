//! A radial wave. Its mid-height contours stay put as the amplitude changes.
use super::{Chart, SIZE};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use three_rs::core::BufferAttribute;
use three_rs::materials::Side;
use three_rs::{
    plane_geometry, BufferGeometry, Color, DirectionalLight, HemisphereLight, Line, Mesh,
    MeshBasicNodeMaterial, Vector3,
};

const SEGMENTS: usize = SIZE * 16;
const MID_HEIGHT: f64 = 1.5;
const MAX_AMPLITUDE: f64 = 1.2;

pub fn build() -> Chart {
    let mut plane = plane_geometry(SIZE as f64, SIZE as f64, SEGMENTS, SEGMENTS);
    plane.rotate_x(-FRAC_PI_2);
    plane.set_attribute(
        "color",
        BufferAttribute::new(vec![0.; (SEGMENTS + 1).pow(2) * 3], 3),
    );
    let mut material = MeshBasicNodeMaterial::phong(Color::from_hex(0xffffff));
    material.vertex_colors = true;
    material.side = Side::Double;
    let chart = Chart::new(Mesh::new(Rc::new(plane), material));
    update(&chart, MAX_AMPLITUDE);
    let key = DirectionalLight::new(Color::from_hex(0xfff4e4), 2.2);
    key.borrow_mut().position.set(-3., 6., 2.);
    chart.scene.add(&key);
    chart.scene.add(&HemisphereLight::new(
        Color::from_hex(0xf0faff),
        Color::from_hex(0x829fc4),
        1.6,
    ));

    // The two complete zero crossings of cos(radius * π/2) inside the grid.
    const LINE_LIFT: f64 = 0.025;
    for radius in [1., 3.] {
        let points: Vec<_> = (0..=SEGMENTS)
            .map(|i| {
                let angle = TAU * i as f64 / SEGMENTS as f64;
                Vector3::new(
                    radius * angle.cos(),
                    MID_HEIGHT + LINE_LIFT,
                    radius * angle.sin(),
                )
            })
            .collect();
        let mut geometry = BufferGeometry::new();
        geometry.set_from_points(&points);
        let mut dash = MeshBasicNodeMaterial::line_dashed(Color::from_hex(0xffffff));
        dash.dash_size = 0.14;
        dash.gap_size = 0.08;
        let line = Line::new(Rc::new(geometry), dash);
        chart.scene.add(Line::compute_line_distances(&line));
    }
    chart
}

pub fn update(chart: &Chart, amplitude: f64) {
    let data = chart.data.borrow();
    let geometry = data.geometry().unwrap();
    let positions = geometry.position().unwrap();
    let normals = geometry.get_attribute("normal").unwrap();
    let colors = geometry.get_attribute("color").unwrap();
    let mut p = positions.array_mut();
    let mut n = normals.array_mut();
    let mut c = colors.array_mut();
    for i in (0..p.len()).step_by(3) {
        let (x, z) = (p[i] as f64, p[i + 2] as f64);
        let radius = x.hypot(z);
        let (sin, cos) = (FRAC_PI_2 * radius).sin_cos();
        let wave = amplitude * cos;
        p[i + 1] = (MID_HEIGHT + wave) as f32;
        // Analytic normal (-dy/dx, 1, -dy/dz), vertical at the origin.
        let slope = if radius == 0. {
            0.
        } else {
            amplitude * FRAC_PI_2 * sin / radius
        };
        let mut normal = Vector3::new(x * slope, 1., z * slope);
        normal.normalize();
        n[i..i + 3].copy_from_slice(&[normal.x as f32, normal.y as f32, normal.z as f32]);
        let mut color = Color::from_hex(0x23c6b3);
        let end = if wave < 0. { 0x303aab } else { 0xffbe50 };
        color.lerp(&Color::from_hex(end), wave.abs() / MAX_AMPLITUDE);
        c[i..i + 3].copy_from_slice(&[color.r as f32, color.g as f32, color.b as f32]);
    }
    for attribute in [positions, normals, colors] {
        attribute.set_needs_update();
    }
}
