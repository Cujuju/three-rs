//! Port of `three.js/examples/jsm/utils/GeometryUtils.js`.

use crate::math::Vector3;

/// `hilbert3D( center, size, iterations, v0 … v7 )` — the 3D Hilbert curve's
/// corner points, in visiting order.
///
/// One iteration is eight corners of the cube; each further iteration replaces
/// every corner with a half-size copy under a permutation of the corner
/// indices, so `iterations = n` gives `8^n` points. `webgpu_lines_fat` asks for
/// `hilbert3D( ( 0, 0, 0 ), 20.0, 1, 0 … 7 )` — 64 points, because the port's
/// recursion, like three's, decrements *before* the test and so does one level
/// more than the argument reads.
///
/// The arithmetic is `f64` throughout and the corners come out of `±half`
/// sums, which are exact in binary for `size = 20`; the oracle in
/// `scouts/webgpu_lines_fat/spline_oracle.json` is matched bit for bit by
/// `tests/extras_spline_oracle.rs`.
pub fn hilbert_3d(center: Vector3, size: f64, iterations: i32, v: [usize; 8]) -> Vec<Vector3> {
    let half = size / 2.0;

    let vec_s = [
        Vector3::new(center.x - half, center.y + half, center.z - half),
        Vector3::new(center.x - half, center.y + half, center.z + half),
        Vector3::new(center.x - half, center.y - half, center.z + half),
        Vector3::new(center.x - half, center.y - half, center.z - half),
        Vector3::new(center.x + half, center.y - half, center.z - half),
        Vector3::new(center.x + half, center.y - half, center.z + half),
        Vector3::new(center.x + half, center.y + half, center.z + half),
        Vector3::new(center.x + half, center.y + half, center.z - half),
    ];

    let vec: [Vector3; 8] = std::array::from_fn(|i| vec_s[v[i]]);

    let iterations = iterations - 1;
    if iterations < 0 {
        return vec.to_vec();
    }

    let [v0, v1, v2, v3, v4, v5, v6, v7] = v;
    let children = [
        (vec[0], [v0, v3, v4, v7, v6, v5, v2, v1]),
        (vec[1], [v0, v7, v6, v1, v2, v5, v4, v3]),
        (vec[2], [v0, v7, v6, v1, v2, v5, v4, v3]),
        (vec[3], [v2, v3, v0, v1, v6, v7, v4, v5]),
        (vec[4], [v2, v3, v0, v1, v6, v7, v4, v5]),
        (vec[5], [v4, v3, v2, v5, v6, v1, v0, v7]),
        (vec[6], [v4, v3, v2, v5, v6, v1, v0, v7]),
        (vec[7], [v6, v5, v2, v1, v0, v3, v4, v7]),
    ];

    children
        .into_iter()
        .flat_map(|(center, v)| hilbert_3d(center, half, iterations, v))
        .collect()
}

/// `hilbert3D( center, size, iterations )` with the default corner order.
pub fn hilbert_3d_default(center: Vector3, size: f64, iterations: i32) -> Vec<Vector3> {
    hilbert_3d(center, size, iterations, [0, 1, 2, 3, 4, 5, 6, 7])
}

/// `hilbert2D( center, size, iterations, v0 … v3 )` — the 2D Hilbert curve's
/// corner points in the xz plane, in visiting order. `iterations` counts as in
/// [`hilbert_3d`].
pub fn hilbert_2d(center: Vector3, size: f64, iterations: i32, v: [usize; 4]) -> Vec<Vector3> {
    let half = size / 2.0;

    let vec_s = [
        Vector3::new(center.x - half, center.y, center.z - half),
        Vector3::new(center.x - half, center.y, center.z + half),
        Vector3::new(center.x + half, center.y, center.z + half),
        Vector3::new(center.x + half, center.y, center.z - half),
    ];
    let vec = v.map(|i| vec_s[i]);

    let iterations = iterations - 1;
    if iterations < 0 {
        return vec.to_vec();
    }

    let [v0, v1, v2, v3] = v;
    let children = [
        (vec[0], [v0, v3, v2, v1]),
        (vec[1], [v0, v1, v2, v3]),
        (vec[2], [v0, v1, v2, v3]),
        (vec[3], [v2, v1, v0, v3]),
    ];

    children
        .into_iter()
        .flat_map(|(center, v)| hilbert_2d(center, half, iterations, v))
        .collect()
}

/// `hilbert2D( center, size, iterations )` with the default corner order.
pub fn hilbert_2d_default(center: Vector3, size: f64, iterations: i32) -> Vec<Vector3> {
    hilbert_2d(center, size, iterations, [0, 1, 2, 3])
}

/// `gosper( size )` — the points of a Gosper curve (flowsnake) in the xy
/// plane, `size` apart. three.js returns the same coordinates as one flat
/// array.
pub fn gosper(size: f64) -> Vec<Vector3> {
    const AXIOM: &str = "A";
    const STEPS: usize = 4;
    const RULE_A: &str = "A+BF++BF-FA--FAFA-BF+";
    const RULE_B: &str = "-FA+BFBF++BF+FA--FA-B";
    const TURN: f64 = std::f64::consts::PI / 3.0;

    let mut fractal = AXIOM.to_string();
    for _ in 0..STEPS {
        let mut next = String::new();
        for symbol in fractal.chars() {
            match symbol {
                'A' => next.push_str(RULE_A),
                'B' => next.push_str(RULE_B),
                _ => next.push(symbol),
            }
        }
        fractal = next;
    }

    let mut current = Vector3::new(0.0, 0.0, 0.0);
    let mut angle: f64 = 0.0;
    let mut path = vec![current];
    for symbol in fractal.chars() {
        match symbol {
            '+' => angle += TURN,
            '-' => angle -= TURN,
            'F' => {
                current.x += size * angle.cos();
                current.y += -size * angle.sin();
                path.push(current);
            }
            _ => {}
        }
    }
    path
}
