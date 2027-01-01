override span: f32;
override seabed: f32;
override scale: f32;
override tile: u32;

struct Chunk {
    start: u32,
    cells: u32,
    center: f32,
    uplift: f32,
}
@group(0) @binding(0) var<storage, read_write> vertices: array<vec2u>;
@group(0) @binding(1) var<uniform> chunk: Chunk;

fn point(grid: vec2u) -> vec3f {
    let p = vec2f(grid) * (2.0 / f32(chunk.cells)) - 1.0;
    let ridge = 0.09 * sin(8.0 * p.x + 3.0 * p.y) * cos(6.0 * p.y);
    let dome = max(0.0, 1.0 - dot(p, p) + ridge);
    let y = seabed + min(1.0, dome) * (chunk.uplift - seabed);
    return vec3f(chunk.center + p.x * span * 0.25, y, p.y * span * 0.5);
}

fn triangle(index: u32, a: vec3f, b: vec3f, c: vec3f) {
    // All three corners share one palette index, including along the shore.
    let slot = select(0.0, 1.0, a.y + b.y + c.y > 0.45) / 32767.0;
    let corners = array(a, b, c);
    for (var i = 0u; i < 3u; i++) {
        let p = corners[i] / scale;
        vertices[index + i] = vec2u(pack2x16snorm(p.xy), pack2x16snorm(vec2f(p.z, slot)));
    }
}

@compute @workgroup_size(tile, tile)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if (any(id.xy >= vec2u(chunk.cells))) { return; }
    let base = chunk.start + (id.y * chunk.cells + id.x) * 6u;
    let a = point(id.xy);
    let b = point(id.xy + vec2u(0, 1));
    let c = point(id.xy + vec2u(1, 0));
    let d = point(id.xy + vec2u(1, 1));
    triangle(base, a, b, c);
    triangle(base + 3u, c, b, d);
}
