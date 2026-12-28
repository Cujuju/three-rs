//! Rung 12, step 1's gate: `Points` rendered headless through the real
//! renderer, read back, and checked against pixels worked out from the camera
//! alone. Nothing here is derived from an image.
//!
//! `new OrthographicCamera( 0, W, H, 0, 0, 1 )` with the camera at `z = 1`
//! makes one world unit one pixel, so a vertex at world `( x, y )` lands in
//! framebuffer column `x` and row `H - y`; a vertex at `i + 0.5` sits on the
//! centre of column `i`, which is the one place a point's one covered pixel is
//! not a tie. What the assertions catch, all silent-wrong-pixel failures:
//!
//! - **`point-list` reaches the pipeline.** `Primitive::of` reads the *object*,
//!   not the material (`WebGPUUtils.getPrimitiveTopology( object, material )`).
//!   With the `triangle-list` a `Mesh` gets, 64 points would draw 21 filled
//!   triangles and every "one pixel, neighbours dark" assertion would fail.
//! - **A point covers exactly one pixel.** wgpu has no point size; three.js'
//!   `PointsNodeMaterial` in this example does not set one either.
//! - **The far-plane trap.** `depthCompare` is `less-equal`, and with
//!   `near = 0`, `far = 1`, camera at `z = 1`, a particle at `z = 0` lands
//!   *exactly* on the far plane at NDC depth 1. Under `less` nothing draws at
//!   all — a whole-frame black failure that the graded image of
//!   `webgpu_compute_points` (a 2x2 block of lit pixels) cannot see.
//! - **`drawRange` clamps the vertex count and `object.count` is the *instance*
//!   count.** The compute-points page leans on both at once: its geometry holds
//!   a single vertex with `drawRange.count = 1`, and `mesh.count = 300000` is
//!   picked up by `RenderObject.getInstanceCount()`
//!   (`src/renderers/common/RenderObject.js:623-627`), giving
//!   `draw( 1, 300000, 0, 0 )`. Get either of the two wrong and the frame is
//!   one point, or 300 000 points stacked on one pixel.

use std::rc::Rc;

use three_rs::core::{BufferAttribute, BufferGeometry};
use three_rs::nodes::tsl::{float, instance_index, position_local, vec2, vec3, vec3_join};
use three_rs::nodes::Type;
use three_rs::{
    plane_geometry, Color, Mesh, OrthographicCamera, PerspectiveCamera, Points, PointsNodeMaterial,
    Renderer, RendererParameters, Scene, Sprite, Vector3,
};

const W: usize = 64;
const H: usize = 64;

/// The grid: 8 x 8 points on pixel centres, 7 pixels apart, inset by 4.
const SIDE: usize = 8;
const STEP: f64 = 7.0;
const INSET: f64 = 4.5;

fn grid(z: f64) -> Vec<Vector3> {
    let mut points = Vec::with_capacity(SIDE * SIDE);
    for j in 0..SIDE {
        for i in 0..SIDE {
            points.push(Vector3::new(
                INSET + STEP * i as f64,
                INSET + STEP * j as f64,
                z,
            ));
        }
    }
    points
}

/// `new OrthographicCamera( 0, W, H, 0, 0, 1 )`, `camera.position.z = 1`: the
/// compute-points example's camera, scaled to pixels.
fn pixel_camera() -> OrthographicCamera {
    let mut camera = OrthographicCamera::new(0.0, W as f64, H as f64, 0.0, 0.0, 1.0);
    camera.node.borrow_mut().position.z = 1.0;
    camera.update_matrix_world();
    camera
}

fn from_points(points: &[Vector3]) -> Rc<BufferGeometry> {
    let mut geometry = BufferGeometry::new();
    geometry.set_from_points(points);
    Rc::new(geometry)
}

fn render(build: impl FnOnce(&Scene)) -> Vec<u8> {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    build(&scene);

    let mut camera = pixel_camera();
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    renderer.render(&scene, &mut camera);

    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w as usize, h as usize), (W, H));
    pixels
}

fn rgb(pixels: &[u8], column: usize, row: usize) -> [u8; 3] {
    let at = (row * W + column) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// The camera flips y, so world `y = i + 0.5` is the centre of row `H - 1 - i`.
fn pixel_of(point: &Vector3) -> (usize, usize) {
    (
        (point.x - 0.5).round() as usize,
        H - 1 - (point.y - 0.5).round() as usize,
    )
}

/// Every point lit, every other pixel dark — the whole frame, not a sample.
#[track_caller]
fn assert_exactly(pixels: &[u8], points: &[Vector3], what: &str) {
    let lit: Vec<(usize, usize)> = points.iter().map(pixel_of).collect();
    for row in 0..H {
        for column in 0..W {
            let expected = lit.contains(&(column, row));
            let got = rgb(pixels, column, row);
            if expected {
                assert_eq!(
                    got,
                    [255, 255, 255],
                    "{what}: ({column}, {row}) holds a point and should be lit"
                );
            } else {
                assert_eq!(
                    got,
                    [0, 0, 0],
                    "{what}: ({column}, {row}) holds no point and should be background"
                );
            }
        }
    }
}

/// A grid of points at mid-depth: position and one-pixel coverage, with the
/// depth edge case kept out of it.
#[test]
fn every_point_lands_on_its_own_pixel() {
    let points = grid(0.5);
    let pixels = render(|scene| {
        scene.add(&Points::new(
            from_points(&points),
            PointsNodeMaterial::points(),
        ));
    });
    assert_exactly(&pixels, &points, "grid at z = 0.5");
}

/// The same grid pushed onto the far plane exactly. `depthCompare: less-equal`
/// draws it; `less` draws nothing.
#[test]
fn points_on_the_far_plane_still_draw() {
    let points = grid(0.0);
    let pixels = render(|scene| {
        scene.add(&Points::new(
            from_points(&points),
            PointsNodeMaterial::points(),
        ));
    });
    assert_exactly(&pixels, &points, "grid at z = 0 (far plane)");
}

/// `geometry.setDrawRange( 0, n )` draws the first `n` vertices and no more.
/// The page sets it to 1.
#[test]
fn draw_range_clamps_the_vertex_count() {
    let points = grid(0.5);
    let drawn = 10;
    let pixels = render(|scene| {
        let mut geometry = BufferGeometry::new();
        geometry.set_from_points(&points);
        geometry.set_draw_range(0, drawn);
        scene.add(&Points::new(
            Rc::new(geometry),
            PointsNodeMaterial::points(),
        ));
    });
    assert_exactly(&pixels, &points[..drawn], "first ten of the grid");
}

/// `points.count = n` is the *instance* count, not a vertex clamp: one vertex
/// drawn `n` times, each instance moved by `instanceIndex`. This is the page's
/// own shape (one vertex, `drawRange.count = 1`, `mesh.count = 300000`), with
/// the storage buffer the positions will come from in step 2 stood in for by
/// arithmetic on `instanceIndex`.
#[test]
fn count_is_the_instance_count() {
    let instances = SIDE;
    let origin = Vector3::new(INSET, INSET, 0.5);

    let mut geometry = BufferGeometry::new();
    geometry.set_from_points(&[origin]);
    geometry.set_draw_range(0, 1);

    let mut material = PointsNodeMaterial::points();
    material.position_node = Some(position_local().add(vec3_join(vec![
        instance_index().to(Type::F32).mul(STEP),
        float(0.0),
        float(0.0),
    ])));

    let pixels = render(|scene| {
        let node = Points::new(Rc::new(geometry), material);
        node.borrow_mut().payload.points_mut().unwrap().count = Some(instances);
        scene.add(&node);
    });

    let expected: Vec<Vector3> = (0..instances)
        .map(|i| Vector3::new(origin.x + STEP * i as f64, origin.y, origin.z))
        .collect();
    assert_exactly(&pixels, &expected, "one vertex, eight instances");
}

/// `new Points( geometry, [ red, green ] )`: each geometry group is drawn with
/// the material its `materialIndex` names, and vertices in no group are not
/// drawn. What an OBJ point cloud with two `usemtl`s loads as.
#[test]
fn groups_pick_their_material() {
    let points = grid(0.5);
    let (first, second, ungrouped) = (10, 20, points.len() - 30);
    let coloured = |hex| {
        let mut material = PointsNodeMaterial::points();
        material.color = Color::from_hex(hex);
        material
    };
    let pixels = render(|scene| {
        let mut geometry = BufferGeometry::new();
        geometry.set_from_points(&points);
        geometry.add_group(0, first, 1);
        geometry.add_group(first, second, 0);
        scene.add(&Points::with_materials(
            Rc::new(geometry),
            vec![coloured(0xff0000), coloured(0x00ff00)],
        ));
    });

    let expected = std::iter::repeat_n([0, 255, 0], first)
        .chain(std::iter::repeat_n([255, 0, 0], second))
        .chain(std::iter::repeat_n([0, 0, 0], ungrouped));
    for (point, colour) in points.iter().zip(expected) {
        let (column, row) = pixel_of(point);
        assert_eq!(rgb(&pixels, column, row), colour, "({column}, {row})");
    }
}

/// A `Float64Array` position, which a PLY file with `double` coordinates loads
/// as, reaches the GPU as 32-bit floats.
#[test]
fn float64_positions_draw() {
    let points = grid(0.5);
    let array = points.iter().flat_map(|p| [p.x, p.y, p.z]).collect();
    let pixels = render(|scene| {
        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::float64(array, 3, false));
        scene.add(&Points::new(
            Rc::new(geometry),
            PointsNodeMaterial::points(),
        ));
    });
    assert_exactly(&pixels, &points, "Float64Array positions");
}

// ---------------------------------------------------------------------------
// PointsNodeMaterial size & sizeAttenuation (issue #9)
// ---------------------------------------------------------------------------

const SIZE_CANVAS: usize = 128;
const NEAR_Z: f64 = 32.0;
const FAR_Z: f64 = 64.0;
const LIT_THRESHOLD: u8 = 128;

/// Measures `(width, height, lit_count)` of the non-background bounding box in
/// an RGBA framebuffer of size `width x height`.
fn lit_extent(pixels: &[u8], width: usize, height: usize) -> (usize, usize, usize) {
    let mut min_x = width;
    let mut max_x = 0usize;
    let mut min_y = height;
    let mut max_y = 0usize;
    let mut count = 0usize;
    for y in 0..height {
        for x in 0..width {
            let at = (y * width + x) * 4;
            if pixels[at] >= LIT_THRESHOLD
                || pixels[at + 1] >= LIT_THRESHOLD
                || pixels[at + 2] >= LIT_THRESHOLD
            {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                count += 1;
            }
        }
    }
    if count == 0 {
        return (0, 0, 0);
    }
    (max_x - min_x + 1, max_y - min_y + 1, count)
}

fn render_sprite_point(
    mut material: PointsNodeMaterial,
    logical_size: usize,
    pixel_ratio: f64,
    perspective: bool,
    camera_z: f64,
) -> (usize, usize, usize) {
    // `PointsNodeMaterial` on a `Sprite` takes `positionNode` for the point
    // centre so the quad's `[-0.5, 0.5]` vertices only contribute the screen-
    // space `offset`, not an extra 1x1 world quad.
    if material.position_node.is_none() {
        material.position_node = Some(vec3(0.0, 0.0, 0.0));
    }
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let sprite = Sprite::new(material);
    scene.add(&sprite);

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(pixel_ratio);
    renderer.set_size(logical_size as f64, logical_size as f64);

    if perspective {
        let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 500.0);
        camera.node.borrow_mut().position.z = camera_z;
        camera.update_matrix_world();
        renderer.render(&scene, &mut camera);
    } else {
        let half = logical_size as f64 * 0.5;
        let mut camera = OrthographicCamera::new(-half, half, half, -half, 0.1, 500.0);
        camera.node.borrow_mut().position.z = camera_z;
        camera.update_matrix_world();
        renderer.render(&scene, &mut camera);
    }

    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    let expected_phys = (logical_size as f64 * pixel_ratio).floor() as usize;
    assert_eq!((w as usize, h as usize), (expected_phys, expected_phys));
    lit_extent(&pixels, w as usize, h as usize)
}

/// Perspective camera with `size_attenuation = true` (the default) scales by
/// `(0.5 * logical_height) / -positionView.z`, and with `size_attenuation = false`
/// keeps a constant pixel extent at every distance.
#[test]
fn sprite_point_size_perspective_attenuation_on_and_off() {
    // At H = 128, scale = 64. At z = 32, scale / d = 2.0; at z = 64, scale / d = 1.0.
    for &(size, near_expected, far_expected) in &[(4.0, 8, 4), (8.0, 16, 8), (16.0, 32, 16)] {
        let mut mat = PointsNodeMaterial::points();
        mat.size = size;
        assert!(mat.size_attenuation, "sizeAttenuation defaults to true");

        let (w_near, h_near, count_near) =
            render_sprite_point(mat.clone(), SIZE_CANVAS, 1.0, true, NEAR_Z);
        assert_eq!(
            (w_near, h_near, count_near),
            (near_expected, near_expected, near_expected * near_expected),
            "perspective attenuated size={size} at z={NEAR_Z}"
        );

        let (w_far, h_far, count_far) = render_sprite_point(mat, SIZE_CANVAS, 1.0, true, FAR_Z);
        assert_eq!(
            (w_far, h_far, count_far),
            (far_expected, far_expected, far_expected * far_expected),
            "perspective attenuated size={size} at z={FAR_Z}"
        );
    }

    // With size_attenuation = false, pixel size equals `size` at both distances.
    for &size in &[4.0, 12.0, 24.0] {
        let expected = size as usize;
        let mut mat = PointsNodeMaterial::points();
        mat.size = size;
        mat.size_attenuation = false;

        for &z in &[NEAR_Z, FAR_Z] {
            let (w, h, count) = render_sprite_point(mat.clone(), SIZE_CANVAS, 1.0, true, z);
            assert_eq!(
                (w, h, count),
                (expected, expected, expected * expected),
                "perspective unattenuated size={size} at z={z}"
            );
        }
    }
}

/// Orthographic cameras ignore `size_attenuation`: point extent stays `size`
/// at both distances whether `size_attenuation` is true or false.
#[test]
fn sprite_point_size_orthographic_ignores_attenuation() {
    for &attenuation in &[true, false] {
        for &size in &[4.0, 12.0, 24.0] {
            let expected = size as usize;
            let mut mat = PointsNodeMaterial::points();
            mat.size = size;
            mat.size_attenuation = attenuation;

            for &z in &[NEAR_Z, FAR_Z] {
                let (w, h, count) = render_sprite_point(mat.clone(), SIZE_CANVAS, 1.0, false, z);
                assert_eq!(
                    (w, h, count),
                    (expected, expected, expected * expected),
                    "orthographic size={size} attenuation={attenuation} at z={z}"
                );
            }
        }
    }
}

/// `screenDPR` scales the drawn point in physical pixels while `scale` uses
/// half the logical height (`0.5 * renderer.size().1`), so DPR is not applied
/// twice when `size_attenuation` is on.
#[test]
fn sprite_point_size_pixel_ratio_and_logical_height() {
    // Logical 64x64 at DPR 2 -> physical 128x128, scale = 0.5 * 64 = 32.
    let logical = 64;
    let dpr = 2.0;

    // Unattenuated: size 8 * DPR 2 = 16 physical px.
    let mut unatt = PointsNodeMaterial::points();
    unatt.size = 8.0;
    unatt.size_attenuation = false;
    assert_eq!(
        render_sprite_point(unatt, logical, dpr, true, NEAR_Z),
        (16, 16, 256),
        "unattenuated DPR=2"
    );

    // Attenuated: scale = 32. At z=32 -> 8 * 2 * (32/32) = 16 px; at z=64 -> 8 px.
    let mut att = PointsNodeMaterial::points();
    att.size = 8.0;
    att.size_attenuation = true;
    assert_eq!(
        render_sprite_point(att.clone(), logical, dpr, true, NEAR_Z),
        (16, 16, 256),
        "attenuated DPR=2 at z=32"
    );
    assert_eq!(
        render_sprite_point(att, logical, dpr, true, FAR_Z),
        (8, 8, 64),
        "attenuated DPR=2 at z=64"
    );
}

/// `size` is a uniform (`materialPointSize`): mutating it between frames
/// changes the rendered point extent without compiling a program or building a
/// pipeline.
#[test]
fn changing_material_size_rebuilds_no_pipeline() {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let mut mat = PointsNodeMaterial::points();
    mat.position_node = Some(vec3(0.0, 0.0, 0.0));
    mat.size = 6.0;
    mat.size_attenuation = false;
    let sprite = Sprite::new(mat);
    scene.add(&sprite);

    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 500.0);
    camera.node.borrow_mut().position.z = FAR_Z;
    camera.update_matrix_world();

    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE_CANVAS as f64, SIZE_CANVAS as f64);

    renderer.render(&scene, &mut camera);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(lit_extent(&pixels, w as usize, h as usize), (6, 6, 36));

    // Mutate `size` without calling `set_needs_update()`.
    sprite
        .borrow_mut()
        .payload
        .sprite_mut()
        .unwrap()
        .material
        .size = 18.0;

    renderer.render(&scene, &mut camera);
    let build = renderer.info().build;
    assert_eq!(
        build.programs_compiled, 0,
        "changing size must not recompile program"
    );
    assert_eq!(
        build.pipelines_built, 0,
        "changing size must not rebuild pipeline"
    );
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(lit_extent(&pixels, w as usize, h as usize), (18, 18, 324));
}

/// `size_node` replaces `size`, and `scale_node` multiplies `pointSize` after
/// attenuation; `Points` primitives always stay 1 pixel regardless of `size`.
#[test]
fn size_node_overrides_size_scale_node_multiplies_and_points_stay_one_pixel() {
    let mut override_mat = PointsNodeMaterial::points();
    override_mat.size = 24.0;
    override_mat.size_node = Some(float(6.0));
    override_mat.size_attenuation = false;
    assert_eq!(
        render_sprite_point(override_mat, SIZE_CANVAS, 1.0, true, FAR_Z),
        (6, 6, 36),
        "size_node overrides material.size"
    );

    let mut scaled_mat = PointsNodeMaterial::points();
    scaled_mat.size = 6.0;
    scaled_mat.scale_node = Some(vec2(2.0, 3.0));
    scaled_mat.size_attenuation = false;
    assert_eq!(
        render_sprite_point(scaled_mat, SIZE_CANVAS, 1.0, true, FAR_Z),
        (12, 18, 12 * 18),
        "scale_node multiplies material.size per axis"
    );

    let mut scaled_att = PointsNodeMaterial::points();
    scaled_att.size = 6.0;
    scaled_att.scale_node = Some(float(2.0));
    scaled_att.size_attenuation = true;
    // scale = 64, z = 32 -> attenuation factor = 2 -> 6 * 2 * 2 = 24.
    assert_eq!(
        render_sprite_point(scaled_att, SIZE_CANVAS, 1.0, true, NEAR_Z),
        (24, 24, 24 * 24),
        "scale_node multiplies attenuated material.size"
    );

    // A `Points` object draws 1-pixel point primitives even with a large `size`.
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    let mut points_mat = PointsNodeMaterial::points();
    points_mat.size = 24.0;
    points_mat.size_attenuation = true;
    scene.add(&Points::new(
        from_points(&[Vector3::new(0.0, 0.0, 0.0)]),
        points_mat,
    ));
    let mut camera = PerspectiveCamera::new(50.0, 1.0, 0.1, 500.0);
    camera.node.borrow_mut().position.z = NEAR_Z;
    camera.update_matrix_world();
    let mut renderer = Renderer::new(RendererParameters::default()).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(SIZE_CANVAS as f64, SIZE_CANVAS as f64);
    renderer.render(&scene, &mut camera);
    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!(
        lit_extent(&pixels, w as usize, h as usize),
        (1, 1, 1),
        "Points primitive ignores size and draws 1 pixel"
    );
}

/// three.js expands every object but `Points`. The offset is added to each
/// corner's own position, so a plane one pixel wide grows by `size` pixels.
#[test]
fn a_mesh_with_a_points_material_is_sized() {
    const PLANE: f64 = 1.0;
    const SIZE: f64 = 16.0;
    let mut mat = PointsNodeMaterial::points();
    mat.size = SIZE;
    let pixels = render(|scene| {
        let mesh = Mesh::new(Rc::new(plane_geometry(PLANE, PLANE, 1, 1)), mat);
        mesh.borrow_mut()
            .position
            .set(W as f64 / 2.0, H as f64 / 2.0, 0.5);
        scene.add(&mesh);
    });
    let (width, height, _) = lit_extent(&pixels, W, H);
    let expected = (PLANE + SIZE) as usize;
    assert_eq!((width, height), (expected, expected));
}
