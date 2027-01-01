use std::rc::Rc;
use three_rs::core::BufferAttribute;
use three_rs::nodes::{node::SettableValue, tsl::*, Type};
use three_rs::{BufferGeometry, Color, LineBasicNodeMaterial, LineSegments, ObjectRef};

pub const TOP: f64 = 3.0;
pub const LENGTH: f64 = 0.75;
pub const SPAN: f64 = 6.0;
const COUNT: usize = 41;

pub struct Streaks {
    pub lines: ObjectRef,
    weather: SettableValue,
}

impl Streaks {
    pub(super) fn new() -> Self {
        let mut geometry = BufferGeometry::new();
        let mut positions = Vec::new();
        let mut seeds = Vec::new();
        for i in 0..COUNT {
            let x = (i as f32 - (COUNT / 2) as f32) * 0.25;
            let phase = (x * 1.5).rem_euclid(1.0);
            let density = (x * 2.5).rem_euclid(1.0);
            for end in [0.0, 1.0] {
                positions.extend([x, 0.0, 2.5]);
                seeds.extend([phase, density, end]);
            }
        }
        geometry.set_attribute("position", BufferAttribute::new(positions, 3));
        geometry.set_attribute("seed", BufferAttribute::new(seeds, 3));
        let seed = attribute("seed", Type::Vec3);
        let (params, weather) = uniform_settable(Type::Vec3, vec![0.0, 1.0, 1.0]);
        let fall = params.x().add(seed.x()).fract().mul(SPAN);
        let y = float(TOP).sub(fall).sub(seed.z().mul(LENGTH));
        let mut material = LineBasicNodeMaterial::line(Color::new(0.2, 0.6, 1.0));
        material.transparent = true;
        material.depth_write = false;
        material.position_node = Some(position_local().set_y(y));
        material.opacity_node = Some(
            params
                .y()
                .mul(float(1.0).sub(seed.z().mul(0.5)))
                .to_varying("streakFade"),
        );
        material.mask_node = Some(seed.y().to_varying("streakDensity").less_than(params.z()));
        let lines = LineSegments::new(Rc::new(geometry), material);
        lines.borrow_mut().frustum_culled = false;
        lines.borrow_mut().render_order = 3.0;
        Self { lines, weather }
    }

    pub fn set(&self, phase: f64, opacity: f64, density: f64) {
        self.weather.set(vec![phase, opacity, density]);
    }
}
