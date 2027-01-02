use serde_json::{json, Map, Value};
use three_rs::core::ObjectRef;
use three_rs::loaders::{Fbx, FbxLoader, Loader};
use three_rs::testing::three_js_dir;

use crate::describe::{clip, materials, number, numbers, object};
use crate::materials::Requests;
use crate::nodes::{light, skin as describe_skin};
use crate::{check, input, oracle};

fn details(node: &ObjectRef, fbx: &Fbx, requests: &Requests) -> Value {
    let o = node.borrow();
    let user_data = ["originalName", "unitScaleFactor"].map(|key| o.user_data.get(key));
    let mut out = json!({
        "userData": user_data,
        "matrixWorld": numbers(&o.matrix_world.elements),
    });
    if let Some(c) = fbx
        .cameras
        .iter()
        .find(|c| ObjectRef::ptr_eq(&c.node, node))
    {
        out["camera"] = numbers(&[c.fov, c.aspect, c.near, c.far]);
    }
    if let Some(light) = light(&o) {
        out["light"] = light;
    }
    if o.geometry().is_some() {
        out["materials"] = materials(&o).map(|m| requests.material(m)).collect();
        out["displacement"] = materials(&o)
            .map(|m| {
                let map = m.displacement_map.as_ref()?;
                let map = requests.describe(Some(map));
                Some(json!([map, number(m.displacement_scale)]))
            })
            .collect();
    }
    let mut morphed = fbx.morph_targets.iter();
    if let Some((_, names)) = morphed.find(|(mesh, _)| ObjectRef::ptr_eq(mesh, node)) {
        let names = names.iter().enumerate();
        let dictionary: Map<_, _> = names.map(|(i, name)| (name.clone(), json!(i))).collect();
        out["morphTargets"] = dictionary.into();
    }
    if let Some(skin) = o.skinned_mesh() {
        out["skin"] = describe_skin(skin);
    }
    out
}

#[test]
fn fbx_matches_three() {
    check("fbx", |bytes, options, _| {
        let requests = Requests::default();
        let mut loader = FbxLoader::with_manager(requests.manager());
        loader.trim_animation_clips = options["trimAnimationClips"] == true;
        let fbx = loader.parse(bytes, "base")?;
        let mut nodes = Vec::new();
        fbx.scene
            .traverse(&mut |node| nodes.push(details(node, &fbx, &requests)));
        Ok(json!({
            "scene": object(&fbx.scene),
            "nodes": nodes,
            "animations": fbx.animations.iter().map(clip).collect::<Vec<_>>(),
        }))
    });
}

#[test]
fn an_embedded_image_is_decoded() {
    let bytes = input(&oracle("fbx")["embedded_image"]);
    let scene = FbxLoader::new().parse(&bytes, "").unwrap().scene;
    let mesh = scene.children()[0].clone();
    let map = mesh.borrow().material().unwrap().map.clone().unwrap();
    let image = map.borrow();
    assert_eq!((image.width, image.height), (1, 1));
    assert_eq!(image.data.as_deref(), Some(&[255, 128, 0, 255][..]));
}

/// Models in a chain of `links` connections, each below the next.
fn chain(links: usize, last: usize) -> Vec<u8> {
    let models = (1..=links).map(|i| format!("\tModel: {i}, \"Model::m\", \"Null\" {{\n\t}}\n"));
    let parent = |i: usize| if i == links { last } else { i + 1 };
    let connections = (1..=links).map(|i| format!("\tC: \"OO\",{i},{}\n", parent(i)));
    let models: String = models.collect();
    let connections: String = connections.collect();
    format!("; FBX 7.4.0 project file\nFBXHeaderExtension:  {{\n\tFBXVersion: 7400\n}}\nObjects:  {{\n{models}}}\nConnections:  {{\n{connections}}}\n")
        .into_bytes()
}

#[test]
fn models_too_deep_or_inside_themselves_are_refused() {
    let parse = |links, last| FbxLoader::new().parse(&chain(links, last), "");
    assert!(parse(100, 0).is_ok());
    assert!(parse(100_000, 0).is_err());
    assert!(parse(2, 1).is_err());
}

/// With the textures next to them, where the oracle only asks for them.
#[test]
fn vendor_files_load_with_their_textures() {
    let models = three_js_dir().join("examples/models/fbx");
    for (file, widths) in [
        ("archer/ArcherRi01", vec![256, 512]),
        ("monkey_embedded_texture", vec![1024]),
    ] {
        let path = models.join(format!("{file}.fbx"));
        let scene = FbxLoader::new().load(path).unwrap().scene;
        let mut sizes = Vec::new();
        scene.traverse(&mut |node| {
            let maps = materials(&node.borrow())
                .filter_map(|m| m.map.clone())
                .collect::<Vec<_>>();
            sizes.extend(maps.iter().map(|map| map.borrow().width));
        });
        assert_eq!(sizes, widths, "{file}");
    }
}
