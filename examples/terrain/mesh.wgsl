// One invocation emits both triangles of a height-field cell.
override cells: u32;
override span: f32;
override tile: u32;

struct Vertex {
    position: vec4f,
    normal: vec4f,
}
@group(0) @binding(0) var<storage, read_write> vertices: array<Vertex>;
@group(0) @binding(1) var<uniform> uplift: f32;

fn height(p: vec2f) -> f32 {
    let summit = p - vec2f(-0.18, 0.12);
    let ridge = 0.28 * sin(8.0 * p.x + 3.0 * p.y) * cos(6.0 * p.y);
    let dome = uplift * exp(-5.0 * dot(summit, summit));
    return dome + ridge - 0.65 * dot(p, p) + 0.12;
}

fn vertex(grid: vec2u) -> Vertex {
    let stepSize = 2.0 / f32(cells);
    let p = vec2f(grid) * stepSize - 1.0;
    let dx = vec2f(stepSize, 0.0);
    let dz = dx.yx;
    let normal = normalize(vec3f(
        height(p - dx) - height(p + dx),
        span * stepSize,
        height(p - dz) - height(p + dz)
    ));
    let xz = p * (span * 0.5);
    return Vertex(vec4f(xz.x, height(p), xz.y, 1.0), vec4f(normal, 0.0));
}

@compute @workgroup_size(tile, tile)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if (any(id.xy >= vec2u(cells))) { return; }
    let base = (id.y * cells + id.x) * 6u;
    let a = vertex(id.xy);
    let b = vertex(id.xy + vec2u(0, 1));
    let c = vertex(id.xy + vec2u(1, 0));
    let d = vertex(id.xy + vec2u(1, 1));
    vertices[base] = a;
    vertices[base + 1u] = b;
    vertices[base + 2u] = c;
    vertices[base + 3u] = c;
    vertices[base + 4u] = b;
    vertices[base + 5u] = d;
}
