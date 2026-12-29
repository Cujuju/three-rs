//! `three.js/examples/jsm/math` and `OctreeHelper` against three.js itself,
//! run under Node by `tools/addons_math_reference.mjs`. Each case repeats the
//! script's, in the same order.

mod support;

use std::rc::Rc;

use serde_json::{json, Value};
use support::oracle::{assert_same, geometry, optional, random_source, random_vector, run, vector};
use three_rs::addons::helpers::OctreeHelper;
use three_rs::addons::math::{
    Capsule, ColorConverter, ConvexHull, HalfEdge, Lut, MeshSurfaceSampler, Obb, Octree,
    OctreeCollision, TriangleCollision,
};
use three_rs::core::{BufferAttribute, BufferGeometry, ObjectRef};
use three_rs::geometries::{box_geometry, sphere_geometry, torus_knot_geometry};
use three_rs::math::{
    Box3, Color, ColorManagement, ColorSpace, Matrix4, Plane, Quaternion, Ray, Sphere, Triangle,
    Vector3,
};
use three_rs::objects::{Group, Mesh};

type Random<'a> = &'a mut dyn FnMut() -> f64;

fn random_box(random: Random) -> Box3 {
    let points = [random_vector(random, 4.0), random_vector(random, 4.0)];
    *Box3::default().set_from_points(&points)
}

fn random_capsule(random: Random) -> Capsule {
    let start = random_vector(random, 4.0);
    let end = random_vector(random, 4.0);
    Capsule::new(start, end, 0.1 + random())
}

fn random_ray(random: Random) -> Ray {
    let origin = random_vector(random, 8.0);
    Ray::new(origin, random_vector(random, 2.0).normalized())
}

fn random_sphere(random: Random, scale: f64, min_radius: f64) -> Sphere {
    let center = random_vector(random, scale);
    Sphere::new(center, min_radius + random())
}

fn box3(b: &Box3) -> Value {
    json!([b.min.to_array(), b.max.to_array()])
}

fn times(n: usize, f: impl FnMut(usize) -> Value) -> Value {
    (0..n).map(f).collect()
}

fn capsules() -> Value {
    let random = &mut random_source(1);
    times(200, |_| {
        let mut capsule = random_capsule(random);
        let hits = capsule.intersects_box(&random_box(random));
        let center = capsule.get_center().to_array();
        capsule.translate(&random_vector(random, 2.0));
        json!({
            "hits": hits,
            "center": center,
            "start": capsule.start.to_array(),
            "end": capsule.end.to_array(),
            "radius": capsule.radius,
        })
    })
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
    let [x, y, z] = std::array::from_fn(|_| 0.5 + random());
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

fn triangle(t: &Triangle) -> Value {
    json!([t.a.to_array(), t.b.to_array(), t.c.to_array()])
}

fn triangles(list: &[Rc<Triangle>]) -> Value {
    list.iter().map(|t| triangle(t)).collect()
}

fn tree(octree: &Octree) -> Value {
    json!({
        "box": optional(octree.box3, |b| box3(&b)),
        "triangles": triangles(octree.triangles()),
        "subTrees": octree.sub_trees().iter().map(tree).collect::<Value>(),
    })
}

fn collision(hit: Option<OctreeCollision>) -> Value {
    optional(
        hit,
        |c| json!({ "normal": c.normal.to_array(), "depth": c.depth }),
    )
}

fn contact(hit: Option<TriangleCollision>) -> Value {
    optional(hit, |c| {
        json!({
            "normal": c.normal.to_array(),
            "point": c.point.to_array(),
            "depth": c.depth,
        })
    })
}

#[test]
fn invalid_indices_do_not_enter_spatial_queries() {
    let mut invalid = box_geometry(1.0, 1.0, 1.0, 1, 1, 1);
    invalid.set_index(&[0, 1, u32::MAX]);
    let geometry = Rc::new(invalid);
    let mut sampler = MeshSurfaceSampler::new(geometry.clone());
    assert!(sampler.build().sample(&mut random_source(5)).is_none());

    let mut tree = Octree::default();
    tree.from_graph_node(&Mesh::new(geometry, None));
    assert!(tree.ray_intersect(&Ray::default()).is_none());
}

fn octrees() -> Value {
    let mut octree = Octree::default();
    octree.from_graph_node(&scene());
    let random = &mut random_source(7);

    let queries = times(150, |_| {
        let capsule = random_capsule(random);
        let sphere = random_sphere(random, 5.0, 0.1);
        let bounds = random_box(random);
        let ray = random_ray(random);
        json!({
            "capsule": collision(octree.capsule_intersect(&capsule)),
            "sphere": collision(octree.sphere_intersect(&sphere)),
            "box": collision(octree.box_intersect(&bounds)),
            "ray": optional(octree.ray_intersect(&ray), |hit| json!({
                "distance": hit.distance,
                "triangle": triangle(&hit.triangle),
                "position": hit.position.to_array(),
            })),
        })
    });

    let lists = times(10, |_| {
        let capsule = random_capsule(random);
        let sphere = Sphere::new(random_vector(random, 5.0), 0.5);
        let bounds = random_box(random);
        let ray = random_ray(random);
        json!({
            "capsule": triangles(&octree.get_capsule_triangles(&capsule)),
            "sphere": triangles(&octree.get_sphere_triangles(&sphere)),
            "box": triangles(&octree.get_box_triangles(&bounds)),
            "ray": triangles(&octree.get_ray_triangles(&ray)),
        })
    });

    let contacts = times(300, |_| {
        let [a, b, c] = std::array::from_fn(|_| random_vector(random, 4.0));
        let t = Triangle::new(a, b, c);
        let capsule = random_capsule(random);
        let sphere = random_sphere(random, 3.0, 0.0);
        let bounds = random_box(random);
        json!({
            "capsule": contact(octree.triangle_capsule_intersect(&capsule, &t)),
            "sphere": contact(octree.triangle_sphere_intersect(&sphere, &t)),
            "box": contact(octree.triangle_box_intersect(&bounds, &t)),
        })
    });

    let helper = OctreeHelper::new(&octree, Color::from_hex(0xffff00));
    let node = helper.node.borrow();
    json!({
        "tree": tree(&octree),
        "bounds": box3(&octree.bounds),
        "queries": queries,
        "lists": lists,
        "contacts": contacts,
        "helper": {
            "type": node.object_type,
            "color": node.material().expect("a line has a material").color.to_array(),
            "geometry": geometry(node.geometry().expect("a line has a geometry")),
        },
    })
}

fn color_spaces() -> Value {
    let all = [
        ColorSpace::LinearSrgb,
        ColorSpace::Srgb,
        ColorSpace::DisplayP3,
        ColorSpace::LinearDisplayP3,
        ColorSpace::LinearRec2020,
        ColorSpace::ExtendedSrgb,
    ];
    let management = ColorManagement::default();
    let convert = |from: ColorSpace, to: ColorSpace| {
        let mut color = Color::new(0.3, 0.5, 0.7);
        management.convert(&mut color, from, to);
        json!(color.to_array())
    };
    let style = |space: &ColorSpace| json!(Color::new(0.3, 0.5, 0.7).get_style_in(*space));
    json!({
        "convert": all.map(|from| all.map(|to| convert(from, to))),
        "getRGB": all.map(|space| Color::new(1.0, 0.25, 0.125).get_rgb(space).to_array()),
        "setRGB": all.map(|space| Color::default().set_rgb(0.5, 0.5, 0.5, space).to_array()),
        "primaries": all.map(|space| management.get_primaries(space)),
        "luminance": all.map(|space| management.get_luminance_coefficients(Some(space))),
        "style": all[..5].iter().map(style).collect::<Value>(),
    })
}

#[test]
fn math_addons_match_three_js() {
    let Some(expected) = run("addons_math_reference.mjs") else {
        return;
    };
    assert_same(&capsules(), &expected["capsules"], "Capsule");
    assert_same(&colors(), &expected["colors"], "ColorConverter");
    assert_same(&hulls(), &expected["hulls"], "ConvexHull");
    assert_same(&luts(), &expected["luts"], "Lut");
    assert_same(&samples(), &expected["samples"], "MeshSurfaceSampler");
    assert_same(&obbs(), &expected["obbs"], "OBB");
    assert_same(&octrees(), &expected["octree"], "Octree");
    assert_same(&color_spaces(), &expected["colorSpaces"], "ColorSpaces");
}
