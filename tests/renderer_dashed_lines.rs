//! GPU readback gate for dashed lines across all line kinds:
//!
//! - thin `Line` (`LineDashedNodeMaterial`) with unequal `dash_size` / `gap_size`
//!   and `scale != 1`
//! - thin `LineSegments` (`LineDashedNodeMaterial`) with unequal `dash_size` /
//!   `gap_size` and `scale != 1`
//! - wide `Line2` (`Line2NodeMaterial { dashed: true, .. }`) with unequal
//!   `dash_size` / `gap_size` and `scale != 1`, across `world_units` off/on,
//!   `alpha_to_coverage` off/on, MSAA off/on, and `dash_offset`
//! - wide `LineSegments2` (`Line2NodeMaterial { dashed: true, .. }`) with
//!   unequal `dash_size` / `gap_size` and `scale != 1`
//! - animating `dash_offset` from `0.0` without `set_needs_update()` using
//!   `offset_node = Some(material_line_dash_offset())` on both thin and wide
//!   lines
//!
//! Every test renders through an orthographic pixel-aligned camera
//! (`0..W`, `0..H`) on a black background and checks both dash (white) and gap
//! (background) pixels away from segment transitions, so each test fails
//! without dashing or if `scale`, `dash_size`, `gap_size`, or segment-end
//! distance scaling is dropped or swapped.

use std::rc::Rc;

use three_rs::addons::lines::{Line2, LineGeometry, LineSegments2, LineSegmentsGeometry};
use three_rs::core::BufferGeometry;
use three_rs::materials::{Line2NodeMaterial, LineDashedNodeMaterial};
use three_rs::nodes::tsl::{float, material_line_dash_offset};
use three_rs::{
    Color, Line, LineSegments, OrthographicCamera, Renderer, RendererParameters, Scene, Vector3,
};

const W: usize = 96;
const H: usize = 64;

/// Unequal dash/gap sizes with `scale = 2.0`: scaled period is `12 + 20 = 32`
/// (= 16 world px), so each period is a 6 px dash (`d mod 16 in [0, 6)`)
/// followed by a 10 px gap (`d mod 16 in [6, 16)`).
///
/// Sampling at `d = 3` (dash) and `d = 8` (gap):
/// - if `scale` is uploaded as `1.0`, `d = 8` has `8 <= 12` (drawn instead of gap);
/// - if `dash_size` is uploaded as `gap_size` (`20`), `d = 8` has `16 <= 20` (drawn);
/// - if `scale` is dropped from a wide segment's end distance, `d = 8` interpolates
///   near `8 <= 12` (drawn instead of gap).
const DASH_SIZE: f64 = 12.0;
const GAP_SIZE: f64 = 20.0;
const DASH_SCALE: f64 = 2.0;

fn pixel_camera() -> OrthographicCamera {
    OrthographicCamera::new(0.0, W as f64, H as f64, 0.0, -1.0, 1.0)
}

fn from_points(points: &[Vector3]) -> Rc<BufferGeometry> {
    let mut geometry = BufferGeometry::new();
    geometry.set_from_points(points);
    Rc::new(geometry)
}

fn new_renderer(antialias: bool) -> Renderer {
    let mut params = RendererParameters::default();
    params.antialias = antialias;
    let mut renderer = Renderer::new(params).unwrap();
    renderer.set_pixel_ratio(1.0);
    renderer.set_size(W as f64, H as f64);
    renderer
}

fn render(antialias: bool, build: impl FnOnce(&Scene)) -> Vec<u8> {
    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));
    build(&scene);

    let mut camera = pixel_camera();
    let mut renderer = new_renderer(antialias);
    renderer.render(&scene, &mut camera);

    let (w, h, pixels) = renderer.read_canvas_pixels().unwrap();
    assert_eq!((w as usize, h as usize), (W, H));
    pixels
}

fn rgb(pixels: &[u8], column: usize, row: usize) -> [u8; 3] {
    let at = (row * W + column) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

fn row_of(y: f64) -> usize {
    H - 1 - (y - 0.5).round() as usize
}

#[track_caller]
fn assert_dash(pixels: &[u8], column: usize, row: usize, what: &str) {
    assert_eq!(
        rgb(pixels, column, row),
        [255, 255, 255],
        "{what}: pixel ({column}, {row}) should be inside a dash"
    );
}

#[track_caller]
fn assert_gap(pixels: &[u8], column: usize, row: usize, what: &str) {
    assert_eq!(
        rgb(pixels, column, row),
        [0, 0, 0],
        "{what}: pixel ({column}, {row}) should be inside a gap"
    );
}

/// Thin `Line` with unequal `dash_size = 12`, `gap_size = 20`, `scale = 2`:
/// 6 px dashes and 10 px gaps along x in [8.5, 72.5].
#[test]
fn thin_line_renders_dashes_and_gaps() {
    let y = 32.5;
    let row = row_of(y);
    let mut material = LineDashedNodeMaterial::line_dashed(Color::from_hex(0xffffff));
    material.dash_size = DASH_SIZE;
    material.gap_size = GAP_SIZE;
    material.scale = DASH_SCALE;

    let pixels = render(false, |scene| {
        let line = Line::new(
            from_points(&[Vector3::new(8.5, y, 0.0), Vector3::new(72.5, y, 0.0)]),
            material,
        );
        Line::compute_line_distances(&line);
        scene.add(&line);
    });

    for period in 0..3 {
        let base = 8 + period * 16;
        // d = 3 -> scaled 6 <= 12 (dash); d = 8 -> scaled 16 > 12 (gap); d = 12 -> 24 > 12 (gap).
        assert_dash(&pixels, base + 3, row, "thin Line dash");
        assert_gap(&pixels, base + 8, row, "thin Line early gap");
        assert_gap(&pixels, base + 12, row, "thin Line late gap");
    }
}

/// `dash_offset`, `scale`, and node overrides shift and scale the pattern on a
/// thin `Line`.
#[test]
fn thin_line_dash_offset_scale_and_node_overrides() {
    let y = 32.5;
    let row = row_of(y);

    // Offset by 16 in scaled units (= 8 px) shifts the 6 px dash from [0, 6) to [8, 14).
    let mut offset_mat = LineDashedNodeMaterial::line_dashed(Color::from_hex(0xffffff));
    offset_mat.dash_size = DASH_SIZE;
    offset_mat.gap_size = GAP_SIZE;
    offset_mat.scale = DASH_SCALE;
    offset_mat.dash_offset = 16.0;

    let pixels = render(false, |scene| {
        let line = Line::new(
            from_points(&[Vector3::new(8.5, y, 0.0), Vector3::new(72.5, y, 0.0)]),
            offset_mat,
        );
        Line::compute_line_distances(&line);
        scene.add(&line);
    });
    for period in 0..3 {
        let base = 8 + period * 16;
        // d = 3 -> (6 + 16) mod 32 = 22 > 12 (gap); d = 10 -> (20 + 16) mod 32 = 4 <= 12 (dash).
        assert_gap(&pixels, base + 3, row, "thin Line offset gap");
        assert_dash(&pixels, base + 10, row, "thin Line offset dash");
    }

    // Node overrides reproduce the same shifted unequal pattern.
    let mut node_mat = LineDashedNodeMaterial::line_dashed(Color::from_hex(0xffffff));
    node_mat.dash_size_node = Some(float(DASH_SIZE));
    node_mat.gap_size_node = Some(float(GAP_SIZE));
    node_mat.dash_scale_node = Some(float(DASH_SCALE));
    node_mat.offset_node = Some(float(16.0));

    let pixels = render(false, |scene| {
        let line = Line::new(
            from_points(&[Vector3::new(8.5, y, 0.0), Vector3::new(72.5, y, 0.0)]),
            node_mat,
        );
        Line::compute_line_distances(&line);
        scene.add(&line);
    });
    assert_gap(&pixels, 8 + 3, row, "thin Line node override gap");
    assert_dash(&pixels, 8 + 10, row, "thin Line node override dash");
}

/// Thin `LineSegments` with unequal `dash_size = 12`, `gap_size = 20`,
/// `scale = 2`: two separate horizontal segments, each with dashes and gaps.
#[test]
fn thin_line_segments_renders_dashes_and_gaps() {
    let y0 = 20.5;
    let y1 = 44.5;
    let mut material = LineDashedNodeMaterial::line_dashed(Color::from_hex(0xffffff));
    material.dash_size = DASH_SIZE;
    material.gap_size = GAP_SIZE;
    material.scale = DASH_SCALE;

    let pixels = render(false, |scene| {
        let segs = LineSegments::new(
            from_points(&[
                Vector3::new(8.5, y0, 0.0),
                Vector3::new(56.5, y0, 0.0),
                Vector3::new(8.5, y1, 0.0),
                Vector3::new(56.5, y1, 0.0),
            ]),
            material,
        );
        LineSegments::compute_line_distances(&segs);
        scene.add(&segs);
    });

    // Segment 1 length is 48 px (3 full 16 px periods), so segment 2 starts at phase 0.
    for (row, label) in [(row_of(y0), "segment 1"), (row_of(y1), "segment 2")] {
        for period in 0..3 {
            let base = 8 + period * 16;
            assert_dash(&pixels, base + 3, row, label);
            assert_gap(&pixels, base + 8, row, label);
            assert_gap(&pixels, base + 12, row, label);
        }
    }
}

/// Wide `Line2` with `dashed: true`, unequal `dash_size = 12`, `gap_size = 20`,
/// and `scale = 2` across all `(world_units, alpha_to_coverage, antialias)`
/// combinations and `dash_offset`.
#[test]
fn wide_line2_renders_dashes_and_gaps_for_screen_and_world_units() {
    let y = 32.5;
    let row = row_of(y);

    for (world_units, alpha_to_coverage, antialias, label) in [
        (false, false, false, "screen-space a2c=false"),
        (false, true, false, "screen-space a2c=true single-sample"),
        (false, true, true, "screen-space a2c=true msaa"),
        (true, false, false, "world-units a2c=false"),
        (true, true, false, "world-units a2c=true single-sample"),
        (true, true, true, "world-units a2c=true msaa"),
    ] {
        let mut geometry = LineGeometry::new();
        geometry.set_positions(&[8.5, y as f32, 0.0, 72.5, y as f32, 0.0]);
        let mut material = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
        material.linewidth = 4.0;
        material.dashed = true;
        material.dash_size = DASH_SIZE;
        material.gap_size = GAP_SIZE;
        material.scale = DASH_SCALE;
        material.world_units = world_units;
        material.alpha_to_coverage = alpha_to_coverage;

        let pixels = render(antialias, |scene| {
            let line = Line2::new(&geometry, material);
            Line2::compute_line_distances(&line);
            scene.add(&line);
        });

        for period in 0..3 {
            let base = 8 + period * 16;
            assert_dash(&pixels, base + 3, row, label);
            // Wide line covers neighbouring row as well as centerline.
            assert_dash(&pixels, base + 3, row - 1, label);
            assert_gap(&pixels, base + 8, row, label);
            assert_gap(&pixels, base + 8, row - 1, label);
            assert_gap(&pixels, base + 12, row, label);
        }
    }

    // Verify `dash_offset` shifts dashes into gaps on wide lines.
    let mut geometry = LineGeometry::new();
    geometry.set_positions(&[8.5, y as f32, 0.0, 72.5, y as f32, 0.0]);
    let mut material = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
    material.linewidth = 4.0;
    material.dashed = true;
    material.dash_size = DASH_SIZE;
    material.gap_size = GAP_SIZE;
    material.scale = DASH_SCALE;
    material.dash_offset = 16.0;
    material.alpha_to_coverage = false;

    let pixels = render(false, |scene| {
        let line = Line2::new(&geometry, material);
        Line2::compute_line_distances(&line);
        scene.add(&line);
    });
    for period in 0..3 {
        let base = 8 + period * 16;
        assert_gap(&pixels, base + 3, row, "wide Line2 offset gap");
        assert_dash(&pixels, base + 10, row, "wide Line2 offset dash");
    }
}

/// Wide `LineSegments2` with `dashed: true`, unequal `dash_size = 12`,
/// `gap_size = 20`, and `scale = 2`: two independent horizontal segments, both
/// dashed.
#[test]
fn wide_line_segments2_renders_dashes_and_gaps() {
    let y0 = 20.5;
    let y1 = 44.5;
    let mut geometry = LineSegmentsGeometry::new();
    geometry.set_positions(vec![
        8.5, y0 as f32, 0.0, 56.5, y0 as f32, 0.0, //
        8.5, y1 as f32, 0.0, 56.5, y1 as f32, 0.0,
    ]);
    let mut material = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
    material.linewidth = 4.0;
    material.dashed = true;
    material.dash_size = DASH_SIZE;
    material.gap_size = GAP_SIZE;
    material.scale = DASH_SCALE;
    material.alpha_to_coverage = false;

    let pixels = render(false, |scene| {
        let segs = LineSegments2::new(&geometry, material);
        LineSegments2::compute_line_distances(&segs);
        scene.add(&segs);
    });

    for (row, label) in [(row_of(y0), "wide seg 1"), (row_of(y1), "wide seg 2")] {
        for period in 0..3 {
            let base = 8 + period * 16;
            assert_dash(&pixels, base + 3, row, label);
            assert_gap(&pixels, base + 8, row, label);
            assert_gap(&pixels, base + 12, row, label);
        }
    }
}

/// Animating `dash_offset` from `0.0` without calling `set_needs_update()` works
/// on both thin (`Line`) and wide (`Line2`) lines when
/// `offset_node = Some(material_line_dash_offset())` binds the uniform up front.
#[test]
fn dash_offset_animates_from_zero_without_needs_update_via_offset_node() {
    let y_thin = 20.5;
    let y_wide = 44.5;
    let row_thin = row_of(y_thin);
    let row_wide = row_of(y_wide);

    let mut scene = Scene::new();
    scene.set_background(Color::from_hex(0x000000));

    let mut thin_mat = LineDashedNodeMaterial::line_dashed(Color::from_hex(0xffffff));
    thin_mat.dash_size = DASH_SIZE;
    thin_mat.gap_size = GAP_SIZE;
    thin_mat.scale = DASH_SCALE;
    thin_mat.dash_offset = 0.0;
    thin_mat.offset_node = Some(material_line_dash_offset());
    let thin = Line::new(
        from_points(&[
            Vector3::new(8.5, y_thin, 0.0),
            Vector3::new(72.5, y_thin, 0.0),
        ]),
        thin_mat,
    );
    Line::compute_line_distances(&thin);
    scene.add(&thin);

    let mut wide_geo = LineGeometry::new();
    wide_geo.set_positions(&[8.5, y_wide as f32, 0.0, 72.5, y_wide as f32, 0.0]);
    let mut wide_mat = Line2NodeMaterial::line2(Color::from_hex(0xffffff));
    wide_mat.linewidth = 4.0;
    wide_mat.dashed = true;
    wide_mat.dash_size = DASH_SIZE;
    wide_mat.gap_size = GAP_SIZE;
    wide_mat.scale = DASH_SCALE;
    wide_mat.dash_offset = 0.0;
    wide_mat.offset_node = Some(material_line_dash_offset());
    wide_mat.alpha_to_coverage = false;
    let wide = Line2::new(&wide_geo, wide_mat);
    Line2::compute_line_distances(&wide);
    scene.add(&wide);

    let mut camera = pixel_camera();
    let mut renderer = new_renderer(false);

    // Frame 1: dash_offset = 0.0 -> d = 3 is dash, d = 10 is gap.
    renderer.render(&scene, &mut camera);
    let (_, _, frame1) = renderer.read_canvas_pixels().unwrap();
    assert_dash(&frame1, 8 + 3, row_thin, "thin frame 1 dash");
    assert_gap(&frame1, 8 + 10, row_thin, "thin frame 1 gap");
    assert_dash(&frame1, 8 + 3, row_wide, "wide frame 1 dash");
    assert_gap(&frame1, 8 + 10, row_wide, "wide frame 1 gap");

    // Frame 2: mutate dash_offset to 16.0 WITHOUT calling set_needs_update().
    thin.borrow_mut()
        .payload
        .line_mut()
        .unwrap()
        .material
        .as_mut()
        .unwrap()
        .dash_offset = 16.0;
    wide.borrow_mut()
        .payload
        .mesh_mut()
        .unwrap()
        .material
        .as_mut()
        .unwrap()
        .dash_offset = 16.0;

    renderer.render(&scene, &mut camera);
    let (_, _, frame2) = renderer.read_canvas_pixels().unwrap();
    assert_gap(&frame2, 8 + 3, row_thin, "thin frame 2 shifted gap");
    assert_dash(&frame2, 8 + 10, row_thin, "thin frame 2 shifted dash");
    assert_gap(&frame2, 8 + 3, row_wide, "wide frame 2 shifted gap");
    assert_dash(&frame2, 8 + 10, row_wide, "wide frame 2 shifted dash");
}
