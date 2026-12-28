//! `webgpu_compute_particles_fluid`'s four kernels with a real time step.
//!
//! The graded frame steps by `1e-5` s, where nothing visibly moves. The single
//! steps here are worked out by hand from the page's kernels, on particles at
//! the centre of a cell in the middle of the box: there the weights along an
//! axis are 1/8, 3/4, 1/8, and `4 Σ w d dᵀ` is the identity, so the grid hands
//! a velocity field that is affine back unchanged. The last case runs the
//! page's own particles for a second, against three's.

#[path = "../examples/webgpu_compute_particles_fluid.rs"]
#[allow(dead_code)]
mod example;

use three_rs::{Renderer, RendererParameters};

const DT: f64 = 1.0 / 60.0;
const GRID: f64 = example::GRID_SIZE as f64;
/// The centre of cell 32, in the box's units.
const CENTRE: f64 = 32.5 / GRID;
const GRAVITY: f64 = -(9.81 * 9.81);

#[derive(Clone, Copy, Debug)]
struct Particle {
    position: [f64; 3],
    velocity: [f64; 3],
    /// By column.
    c: [[f64; 3]; 3],
}

impl Particle {
    fn at_rest(position: [f64; 3]) -> Self {
        Self {
            position,
            velocity: [0.0; 3],
            c: [[0.0; 3]; 3],
        }
    }

    /// As `particleStruct` lays it out.
    fn to_floats(self) -> [f32; example::PARTICLE_STRUCT_SIZE] {
        let mut floats = [0.0; example::PARTICLE_STRUCT_SIZE];
        let rows = [
            self.position,
            self.velocity,
            self.c[0],
            self.c[1],
            self.c[2],
        ];
        for (padded, row) in floats.as_chunks_mut::<4>().0.iter_mut().zip(rows) {
            for (float, value) in padded.iter_mut().zip(row) {
                *float = value as f32;
            }
        }
        floats
    }

    fn from_words(words: &[u32]) -> Self {
        let row = |i: usize| [0, 1, 2].map(|j| f64::from(f32::from_bits(words[i * 4 + j])));
        Self {
            position: row(0),
            velocity: row(1),
            c: [row(2), row(3), row(4)],
        }
    }
}

/// The page's fluid over `particles` alone, with a step of `DT`.
fn fluid(particles: &[Particle]) -> example::Fluid {
    let floats: Vec<f32> = particles.iter().flat_map(|p| p.to_floats()).collect();
    let mut fluid = example::fluid(&floats);
    fluid.dt.set(vec![DT]);
    for kernel in [&mut fluid.p2g1, &mut fluid.p2g2, &mut fluid.g2p] {
        kernel.count = Some(particles.len());
    }
    fluid
}

fn run(fluid: &example::Fluid) -> (Renderer, Vec<Particle>) {
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let particles = advance(&mut renderer, fluid, 1);
    (renderer, particles)
}

/// `steps` steps, and the particles after them.
fn advance(renderer: &mut Renderer, fluid: &example::Fluid, steps: usize) -> Vec<Particle> {
    for _ in 0..steps {
        example::step_simulation(renderer, fluid);
    }
    let words = renderer.read_struct_buffer(&fluid.particle_buffer).unwrap();
    words
        .as_chunks::<{ example::PARTICLE_STRUCT_SIZE }>()
        .0
        .iter()
        .map(|words| Particle::from_words(words))
        .collect()
}

#[track_caller]
fn close(actual: [f64; 3], expected: [f64; 3], tolerance: f64) {
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a - e).abs() < tolerance,
            "expected {expected:?}, got {actual:?}"
        );
    }
}

/// Alone, a particle has no pressure: the grid takes its momentum and gives it
/// back, and it falls.
#[test]
fn one_particle_falls() {
    let mut particle = Particle::at_rest([CENTRE; 3]);
    particle.velocity = [3.0, 1.0, -2.0];
    let fluid = fluid(&[particle]);
    let (mut renderer, result) = run(&fluid);

    let velocity = [3.0, 1.0 + GRAVITY * DT, -2.0];
    close(result[0].velocity, velocity, 1e-3);
    close(
        result[0].position,
        velocity.map(|v| CENTRE + v * DT / GRID),
        1e-6,
    );
    for column in result[0].c {
        close(column, [0.0; 3], 1e-3);
    }

    // Its mass is on the grid and the atomics are cleared for the next step.
    let grid = renderer
        .read_storage_buffer(&fluid.cell_buffer_float)
        .unwrap();
    let mass: f64 = grid
        .as_chunks::<4>()
        .0
        .iter()
        .map(|cell| f64::from(cell[3]))
        .sum();
    assert!((mass - 1.0).abs() < 1e-5, "{mass}");
    assert!(renderer
        .read_struct_buffer(&fluid.cell_buffer)
        .unwrap()
        .iter()
        .all(|&word| word == 0));
}

/// The stress of a lone particle is the viscosity's: `C` loses
/// `4 dt ν / ρ ( C + Cᵀ )`, with `ρ = ( Σ w² )³`.
#[test]
fn viscosity_damps_the_strain() {
    let mut particle = Particle::at_rest([CENTRE; 3]);
    particle.c = [[0.0, 2.0, 0.0], [0.5, 1.0, 0.0], [0.0, 0.0, -1.0]];
    let fluid = fluid(&[particle]);
    let viscosity = 0.05;
    fluid.dynamic_viscosity.set(vec![viscosity]);
    let (_, result) = run(&fluid);

    let density = (0.75f64 * 0.75 + 2.0 * 0.125 * 0.125).powi(3);
    let rate = 4.0 * DT * viscosity / density;
    assert!(rate > 0.01);
    for (i, column) in result[0].c.iter().enumerate() {
        let expected =
            [0, 1, 2].map(|j| particle.c[i][j] - rate * (particle.c[i][j] + particle.c[j][i]));
        close(*column, expected, 1e-3);
    }
}

/// Particles on top of one another are denser than the rest density: the
/// pressure drives them apart, `C = 4 dt p / ρ I`, and moves none of them.
#[test]
fn pressure_expands() {
    let n = 8;
    let fluid = fluid(&vec![Particle::at_rest([CENTRE; 3]); n]);
    fluid.gravity.set(vec![0.0; 3]);
    let (_, result) = run(&fluid);

    let density = n as f64 * (0.75f64 * 0.75 + 2.0 * 0.125 * 0.125).powi(3);
    let pressure = 50.0 * ((density / 1.5).powi(5) - 1.0);
    assert!(pressure > 10.0);
    let rate = 4.0 * DT * pressure / density;
    for particle in result {
        close(particle.position, [CENTRE; 3], 1e-6);
        close(particle.velocity, [0.0; 3], 1e-3);
        for (i, column) in particle.c.iter().enumerate() {
            let mut expected = [0.0; 3];
            expected[i] = rate;
            close(*column, expected, 2e-3);
        }
    }
}

/// `( 1 - 3 d )²` of the force, `d` from the pointer's ray and nothing past a
/// third.
#[test]
fn the_pointer_pushes() {
    let offsets = [0.0, 0.1, 0.35];
    let fluid = fluid(&offsets.map(|d| Particle::at_rest([CENTRE + d, CENTRE, CENTRE])));
    fluid.gravity.set(vec![0.0; 3]);
    fluid
        .mouse_ray_origin
        .set(vec![CENTRE, CENTRE + 2.0, CENTRE]);
    fluid.mouse_ray_direction.set(vec![0.0, -1.0, 0.0]);
    fluid.mouse_force.set(vec![0.0, 0.0, 0.25]);
    let (_, result) = run(&fluid);
    for (particle, d) in result.iter().zip(offsets) {
        let force = 0.25 * (1.0 - 3.0 * d).max(0.0).powi(2) * GRID;
        close(particle.velocity, [0.0, 0.0, force], 2e-3);
    }
}

/// Past the rounded box a particle is pushed back by 1.3 times how far out it
/// would be two steps on, and none leaves the outermost cells.
#[test]
fn the_rounded_box_pushes_back() {
    // Half the box less 9 cells is flat, then 6 cells of rounding.
    let (flat, radius) = ((GRID * 0.5 - 9.0) / GRID, 6.0 / GRID);
    let out = 2.0 / GRID;
    let x = 0.5 + flat + radius + out;
    let fluid = fluid(&[
        Particle::at_rest([x, 0.5, 0.5]),
        Particle::at_rest([2.0, 0.5, 0.5]),
    ]);
    fluid.gravity.set(vec![0.0; 3]);
    let (_, result) = run(&fluid);
    close(result[0].velocity, [-1.3 * out * GRID, 0.0, 0.0], 1e-3);
    close(result[1].position, [(GRID - 1.0) / GRID, 0.5, 0.5], 1e-6);
}

/// The mean position of the page's particles after each ten steps of a second,
/// from three.js r188 running the page's own kernels in Chrome on the machine
/// the port was graded on. Every particle's path depends on all the others', so
/// a mean that agrees to four places is the four kernels agreeing.
const THREE_MEANS: [[f64; 3]; 6] = [
    [0.49988, 0.47537, 0.50081],
    [0.49988, 0.41074, 0.50081],
    [0.49988, 0.31197, 0.50082],
    [0.49987, 0.19815, 0.50082],
    [0.49985, 0.10083, 0.50082],
    [0.49981, 0.03673, 0.50080],
];

#[test]
fn a_second_of_the_page_matches_three() {
    let fluid = example::fluid(&example::particle_array());
    fluid.dt.set(vec![DT]);
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    let (low, high) = (1.0 / GRID - 1e-6, (GRID - 1.0) / GRID + 1e-6);
    for expected in THREE_MEANS {
        let particles = advance(&mut renderer, &fluid, 10);
        let particles = &particles[..example::PARTICLE_COUNT];
        let mut mean = [0.0; 3];
        for particle in particles {
            assert!(
                particle.position.iter().all(|x| (low..=high).contains(x)),
                "{particle:?}"
            );
            for (sum, x) in mean.iter_mut().zip(particle.position) {
                *sum += x / particles.len() as f64;
            }
        }
        close(mean, expected, 1e-4);
    }
}
