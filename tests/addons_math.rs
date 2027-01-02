//! `three.js/examples/jsm/math` against three.js itself, run under Node by
//! `tools/addons_math_reference.mjs`, and `ColorConverter.tests.js`. Each
//! random case repeats the script's, in the same order.

mod support;

use std::rc::Rc;

use serde_json::{json, Value};
use support::close_all;
use support::oracle::{assert_same, optional, random_source, random_vector, run, vector};
use three_rs::addons::geometries::convex_geometry;
use three_rs::addons::math::{
    ColorConverter, ConvexHull, HalfEdge, Hsv, Lut, MeshSurfaceSampler, Obb,
};
use three_rs::core::{BufferAttribute, BufferGeometry, ObjectRef};
use three_rs::geometries::{box_geometry, sphere_geometry, torus_knot_geometry};
use three_rs::math::{Box3, Color, ColorSpace, Matrix4, Plane, Quaternion, Ray, Sphere, Vector3};
use three_rs::objects::{Group, Mesh};

type Random<'a> = &'a mut dyn FnMut() -> f64;

fn random_box(random: Random) -> Box3 {
    let points = [random_vector(random, 4.0), random_vector(random, 4.0)];
    *Box3::default().set_from_points(&points)
}

fn random_ray(random: Random) -> Ray {
    let origin = random_vector(random, 8.0);
    Ray::new(origin, random_vector(random, 2.0).normalized())
}

fn random_sphere(random: Random, scale: f64, min_radius: f64) -> Sphere {
    let center = random_vector(random, scale);
    Sphere::new(center, min_radius + random())
}

fn times(n: usize, f: impl FnMut(usize) -> Value) -> Value {
    (0..n).map(f).collect()
}

fn colors() -> Value {
    let random = &mut random_source(2);
    times(200, |_| {
        let mut color = Color::default();
        let (h, s, v) = (random() * 3.0 - 1.0, random() * 1.2, random() * 1.2);
        ColorConverter::set_hsv(&mut color, h, s, v);
        let hsv = ColorConverter::get_hsv(&color);
        json!({ "color": color.to_array(), "hsv": [hsv.h, hsv.s, hsv.v] })
    })
}

fn hull(hull: &ConvexHull, random: Random) -> Value {
    let faces = hull.faces().iter().enumerate().map(|(i, face)| {
        let edges = [0, 1, 2].map(|edge| HalfEdge::new(i, edge));
        json!({
            "heads": edges.map(|e| hull.head(e)),
            "tails": edges.map(|e| hull.tail(e)),
            "lengths": edges.map(|e| [hull.edge_length(e), hull.edge_length_squared(e)]),
            "twins": edges.map(|e| [hull.twin(e).face, hull.twin(e).edge]),
            "normal": face.normal.to_array(),
            "midpoint": face.midpoint.to_array(),
            "area": face.area,
            "constant": face.constant,
        })
    });
    json!({
        "tolerance": hull.tolerance(),
        "vertices": hull.vertices().iter().map(vector).collect::<Value>(),
        "faces": faces.collect::<Value>(),
        "contains": times(40, |_| json!(hull.contains_point(&random_vector(random, 3.0)))),
        "rays": times(40, |_| optional(hull.intersect_ray(&random_ray(random)), |p| vector(&p))),
    })
}

fn points_of(geometry: &BufferGeometry) -> Vec<Vector3> {
    let position = geometry.position().expect("a position");
    (0..position.count())
        .map(|i| position.get_vector3(i))
        .collect()
}

fn hulls() -> Value {
    let random = &mut random_source(3);
    let points = |points: &[[f64; 3]]| -> Vec<Vector3> {
        points
            .iter()
            .map(|&[x, y, z]| Vector3::new(x, y, z))
            .collect()
    };
    let corners = points_of(&box_geometry(1.0, 2.0, 3.0, 1, 1, 1));
    let sets = [
        (
            "tetrahedron",
            points(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        ),
        ("box", corners.clone()),
        ("grid", points_of(&box_geometry(2.0, 2.0, 2.0, 3, 3, 3))),
        ("sphere", points_of(&sphere_geometry(1.0, 12, 8))),
        (
            "knot",
            points_of(&torus_knot_geometry(1.0, 0.4, 24, 6, 2.0, 3.0)),
        ),
        (
            "cloud",
            (0..200).map(|_| random_vector(random, 3.0)).collect(),
        ),
        (
            "flat",
            points(&[
                [0.0; 3],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.5, 0.5, 0.0],
            ]),
        ),
    ];
    let mut result = serde_json::Map::new();
    for (name, points) in &sets {
        let value = hull(ConvexHull::new().set_from_points(points), random);
        result.insert(name.to_string(), value);
    }
    let object = hull(ConvexHull::new().set_from_object(&scene()), random);
    result.insert("object".into(), object);
    let few = hull(ConvexHull::new().set_from_points(&corners[..3]), random);
    result.insert("few".into(), few);
    Value::Object(result)
}

fn scene() -> ObjectRef {
    let mesh = |geometry: BufferGeometry| Mesh::new(Rc::new(geometry), None);
    let group = Group::new();
    group.borrow_mut().position = Vector3::new(0.5, -1.0, 0.25);
    let floor = mesh(box_geometry(8.0, 0.5, 8.0, 4, 1, 4));
    let knot = mesh(torus_knot_geometry(1.0, 0.3, 32, 6, 2.0, 3.0).to_non_indexed());
    knot.borrow_mut().position = Vector3::new(1.0, 2.0, -1.0);
    knot.borrow_mut().scale = Vector3::new(1.0, 1.5, 1.0);
    let hidden = mesh(sphere_geometry(0.5, 6, 4));
    hidden.borrow_mut().layers.set(1);
    group.add(&floor).add(&knot).add(&hidden);
    group
}

fn luts() -> Value {
    let cases = [
        ("rainbow", 32),
        ("cooltowarm", 8),
        ("blackbody", 1),
        ("grayscale", 100),
        ("custom", 10),
        ("unknown", 5),
    ];
    times(cases.len(), |i| {
        let (name, count) = cases[i];
        let mut lut = Lut::default();
        lut.add_color_map(
            "custom",
            &[(0.0, 0x112233), (0.35, 0xff8000), (1.0, 0x00ff7f)],
        )
        .set_color_map(name, count)
        .set_min(-2.0)
        .set_max(6.0);
        json!({
            "n": lut.n,
            "lut": lut.lut.iter().map(|c| json!(c.to_array())).collect::<Value>(),
            "colors": times(41, |i| {
                optional(lut.get_color(-3.0 + i as f64 / 4.0), |c| json!(c.to_array()))
            }),
            "canvas": lut.create_canvas(),
        })
    })
}

fn samples() -> Value {
    let mut weighted = box_geometry(1.0, 2.0, 3.0, 1, 1, 1);
    let count = weighted.position().expect("a position").count();
    let mut values = random_source(4);
    let colors = (0..count * 3).map(|_| values() as f32).collect();
    weighted.set_attribute("color", BufferAttribute::new(colors, 3));
    let weights = (0..count).map(|i| (i % 3) as f32).collect();
    weighted.set_attribute("weight", BufferAttribute::new(weights, 1));
    let weighted = Rc::new(weighted);
    let mut bare = sphere_geometry(1.0, 8, 6).to_non_indexed();
    bare.delete_attribute("normal");
    bare.delete_attribute("uv");

    let sample = |geometry: Rc<BufferGeometry>, weight: Option<&str>| {
        let mut sampler = MeshSurfaceSampler::new(geometry);
        sampler.set_weight_attribute(weight).build();
        let random = &mut random_source(5);
        times(100, |_| {
            let sample = sampler.sample(random).expect("the mesh has faces");
            json!({
                "position": sample.position.to_array(),
                "normal": sample.normal.to_array(),
                "color": optional(sample.color, |c| json!(c.to_array())),
                "uv": optional(sample.uv, |uv| json!(uv.to_array())),
            })
        })
    };
    json!({
        "weighted": sample(weighted.clone(), Some("weight")),
        "area": sample(weighted, None),
        "bare": sample(Rc::new(bare), None),
    })
}

fn random_obb(random: Random) -> Obb {
    let bounds = random_box(random);
    let position = random_vector(random, 4.0);
    let [x, y, z, w] = std::array::from_fn(|_| random() - 0.5);
    let quaternion = *Quaternion::new(x, y, z, w).normalize();
    // half of them mirrored
    let x = (0.5 + random()) * if random() < 0.5 { -1.0 } else { 1.0 };
    let [y, z] = std::array::from_fn(|_| 0.5 + random());
    let mut matrix = Matrix4::identity();
    matrix.compose(&position, &quaternion, &Vector3::new(x, y, z));

    let mut obb = Obb::default();
    obb.from_box3(&bounds).apply_matrix4(&matrix);
    obb
}

fn obbs() -> Value {
    let random = &mut random_source(6);
    times(200, |_| {
        let (a, b) = (random_obb(random), random_obb(random));
        let point = random_vector(random, 6.0);
        let bounds = random_box(random);
        let sphere = random_sphere(random, 6.0, 0.0);
        let normal = random_vector(random, 2.0).normalized();
        let plane = Plane::new(normal, random() * 4.0 - 2.0);
        let ray = random_ray(random);
        json!({
            "a": [
                json!(a.center.to_array()),
                json!(a.half_size.to_array()),
                json!(a.rotation.to_array()),
            ],
            "size": a.get_size().to_array(),
            "clamped": a.clamp_point(&point).to_array(),
            "contains": a.contains_point(&point),
            "box3": a.intersects_box3(&bounds),
            "sphere": a.intersects_sphere(&sphere),
            "obb": [
                a.intersects_obb(&b, None),
                a.intersects_obb(&b, Some(0.5)),
                a.intersects_obb(&a, None),
            ],
            "plane": a.intersects_plane(&plane),
            "ray": optional(a.intersect_ray(&ray), |p| vector(&p)),
            "hits": a.intersects_ray(&ray),
            "equals": [a.equals(&a.clone()), a.equals(&b)],
        })
    })
}

#[test]
fn math_addons_match_three_js() {
    let expected = run("addons_math_reference.mjs");
    assert_same(&colors(), &expected["colors"], "ColorConverter");
    assert_same(&hulls(), &expected["hulls"], "ConvexHull");
    assert_same(&luts(), &expected["luts"], "Lut");
    assert_same(&samples(), &expected["samples"], "MeshSurfaceSampler");
    assert_same(&obbs(), &expected["obbs"], "OBB");
}

/// three.js throws on points that all lie on one line.
#[test]
fn points_on_a_line_span_no_hull() {
    let points: Vec<Vector3> = (0..5)
        .map(|i| Vector3::new(f64::from(i), 0.0, 0.0))
        .collect();
    assert!(ConvexHull::new()
        .set_from_points(&points)
        .faces()
        .is_empty());
    assert_eq!(convex_geometry(&points).position().unwrap().count(), 0);
}

#[test]
fn a_sampler_of_an_invalid_index_finds_no_face() {
    let mut invalid = box_geometry(1.0, 1.0, 1.0, 1, 1, 1);
    invalid.set_index(&[0, 1, u32::MAX]);
    let mut sampler = MeshSurfaceSampler::new(Rc::new(invalid));
    assert!(sampler.build().sample(&mut random_source(5)).is_none());
}

// --- `ColorConverter.tests.js` -----------------------------------------------

const HSV_EPS: f64 = 1e-12;

fn from_hsv(h: f64, s: f64, v: f64) -> [f64; 3] {
    ColorConverter::set_hsv(&mut Color::default(), h, s, v).to_array()
}

fn hsv_of(r: f64, g: f64, b: f64) -> Hsv {
    ColorConverter::get_hsv(&Color::new(r, g, b))
}

#[test]
fn hsv_achromatic_colors() {
    assert_eq!(from_hsv(0.0, 0.0, 0.0), [0.0; 3], "black, no saturation");
    assert_eq!(from_hsv(0.5, 1.0, 0.0), [0.0; 3], "black, full saturation");
    assert_eq!(from_hsv(0.5, 0.0, 1.0), [1.0; 3], "white");
    assert_eq!(from_hsv(0.5, 0.0, 0.5), [0.5; 3], "gray");

    for v in [0.0, 1.0, 0.5] {
        assert_eq!(hsv_of(v, v, v), Hsv { h: 0.0, s: 0.0, v });
    }
}

#[test]
fn hsv_primary_colors() {
    let primaries = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for (i, [r, g, b]) in primaries.into_iter().enumerate() {
        let h = i as f64 / 3.0;
        close_all(&from_hsv(h, 1.0, 1.0), &[r, g, b], HSV_EPS, "primary");
        assert_eq!(hsv_of(r, g, b), Hsv { h, s: 1.0, v: 1.0 });
    }
}

#[test]
fn hsv_clamps_and_wraps_the_hue() {
    assert_eq!(from_hsv(0.5, 1.0, -1.0), [0.0; 3]);
    assert_eq!(from_hsv(0.5, -1.0, 2.0), [1.0; 3]);
    assert_eq!(from_hsv(0.0, 2.0, 2.0), [1.0, 0.0, 0.0]);
    let expected = from_hsv(0.25, 0.5, 0.75);
    assert_eq!(from_hsv(1.25, 0.5, 0.75), expected);
    assert_eq!(from_hsv(-0.75, 0.5, 0.75), expected);
}

#[test]
fn hsv_round_trip() {
    for hsv in [[0.1, 0.5, 0.75], [0.6, 0.8, 0.2]] {
        let [r, g, b] = from_hsv(hsv[0], hsv[1], hsv[2]);
        let result = hsv_of(r, g, b);
        close_all(&[result.h, result.s, result.v], &hsv, HSV_EPS, "HSV");
    }
}

#[test]
fn hsv_is_in_the_working_color_space() {
    let mut color = Color::default();
    color.set_rgb(0.5, 0.5, 0.5, ColorSpace::Srgb);
    let hsv = ColorConverter::get_hsv(&color);
    assert!((hsv.v - 0.21404114048223255).abs() < 1e-10);
    close_all(
        &from_hsv(hsv.h, hsv.s, hsv.v),
        &color.to_array(),
        HSV_EPS,
        "sRGB gray",
    );
}
