#[path = "paths.rs"]
mod paths;

use super::*;
use std::path::{Path, PathBuf};
use three_rs::loaders::LoadedObject;
use three_rs::textures::{MinFilter, Texture, TextureFilter};

fn texture<'a>(loaded: &'a LoadedObject, id: &str) -> &'a Texture {
    let TextureSource::Texture2D(texture) = &loaded.textures[id] else {
        panic!("expected 2D texture")
    };
    texture
}

fn document() -> Value {
    let mut resources = fixture()["resources"].take();
    resources["metadata"] = json!({"type":"Object"});
    resources["object"] = json!({"type":"Group","uuid":"root"});
    resources
}

fn directory(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn scene_relative_files_and_image_defaults() {
    let mut scene = document();
    scene["images"]
        .as_array_mut()
        .unwrap()
        .push(json!({"uuid":"jpeg","url":"grey.jpg"}));
    scene["textures"]
        .as_array_mut()
        .unwrap()
        .push(json!({"uuid":"photo","image":"jpeg"}));
    let dir = directory("object-files");
    std::fs::write(
        dir.join("grey.jpg"),
        include_bytes!("../image_loaders/files/grey.jpg"),
    )
    .unwrap();
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[255, 128, 0, 255])
            .unwrap();
    }
    std::fs::write(dir.join("pixel.png"), png).unwrap();
    std::fs::write(dir.join("scene.json"), scene.to_string()).unwrap();
    let loaded = ObjectLoader::new().load(dir.join("scene.json")).unwrap();
    let first = texture(&loaded, "first");
    let second = texture(&loaded, "second");
    assert_ne!(first.id(), second.id());
    assert_eq!(
        first.borrow().data.as_deref(),
        Some([255, 128, 0, 255].as_slice())
    );
    assert_eq!(first.borrow().data, texture(&loaded, "third").borrow().data);
    assert_eq!(texture(&loaded, "photo").size(), (45, 37));
    let defaults = &scene["defaults"];
    assert_eq!(defaults["flipY"], first.borrow().flip_y);
    assert_eq!(defaults["generateMipmaps"], first.borrow().generate_mipmaps);
    assert_eq!(first.borrow().min_filter, MinFilter::LinearMipmapLinear);
    assert_eq!(first.borrow().mag_filter, TextureFilter::Linear);
    assert!(!second.borrow().flip_y);
    assert_eq!(second.borrow().min_filter, MinFilter::Nearest);
}

fn logging_manager() -> (LoadingManager, Rc<RefCell<Vec<Value>>>) {
    let manager = LoadingManager::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let events = log.clone();
    manager.set_on_error(move |url| events.borrow_mut().push(json!(["error", url])));
    let events = log.clone();
    manager.set_on_progress(move |url, loaded, total| {
        events
            .borrow_mut()
            .push(json!(["progress", url, loaded, total]))
    });
    let events = log.clone();
    manager.set_on_load(move || events.borrow_mut().push(json!(["load"])));
    (manager, log)
}

#[test]
fn missing_remapped_image_finishes_all_vendor_items() {
    let scene = document();
    let (manager, log) = logging_manager();
    manager.set_url_modifier(|url| match url {
        "maps/pixel.png" => "missing.png".into(),
        data if data.starts_with("data:") => data.to_owned(),
        _ => panic!("unexpected URL {url}"),
    });
    let loader = ObjectLoader::new()
        .with_manager(manager)
        .set_resource_path("maps");
    assert!(
        matches!(loader.parse(&scene), Err(Error::Io { path, .. }) if path == Path::new("missing.png"))
    );
    assert_eq!(json!(log.take()), scene["events"]);
}

#[test]
fn original_directory_precedes_document_remap_and_image_error_is_reported_once() {
    let dir = directory("object-remap");
    let mut scene = fixture()["input"].take();
    scene["images"][0]["url"] = json!("alias");
    let file = dir.join("actual.json");
    std::fs::write(&file, scene.to_string()).unwrap();
    let (manager, log) = logging_manager();
    let file_url = file
        .to_str()
        .unwrap()
        .replace(std::path::MAIN_SEPARATOR, "/");
    let target = file_url.clone();
    manager.set_url_modifier(move |url| match url {
        "virtual/scene.json" => target.clone(),
        "virtual/alias" => "data:image/png;base64,!!".into(),
        _ => panic!("unexpected URL {url}"),
    });
    let loader = ObjectLoader::new()
        .with_manager(manager)
        .set_path("virtual");
    assert!(matches!(
        loader.load("scene.json"),
        Err(Error::Image { .. })
    ));
    assert_eq!(
        json!(log.take()),
        json!([
            ["progress", file_url, 1, 2],
            ["error", "data:image/png;base64,!!"],
            ["progress", "data:image/png;base64,!!", 2, 2],
            ["load"]
        ])
    );
}

#[test]
fn resource_override_and_absolute_url_remap_share_material_handles() {
    let dir = directory("object-override");
    let mut scene = fixture()["input"].take();
    scene["images"][0]["url"] = json!("alias");
    std::fs::write(dir.join("scene.json"), scene.to_string()).unwrap();
    let manager = LoadingManager::new();
    let data = document()["images"][1]["url"]
        .as_str()
        .unwrap()
        .replace("J/E", "J%2FE");
    manager.set_url_modifier(move |url| match url {
        "override/alias" | "https://example.invalid/image" => data.clone(),
        _ if url.ends_with("/scene.json") => url.to_owned(),
        _ => panic!("unexpected URL {url}"),
    });
    let loader = ObjectLoader::new()
        .with_manager(manager)
        .set_path(dir)
        .set_resource_path("override");
    let loaded = loader.load("scene.json").unwrap();
    for id in ["basic", "paint"] {
        assert_eq!(
            loaded.materials[id].material.map.as_ref().unwrap().id(),
            texture(&loaded, "pixel").id()
        );
    }
    scene["images"][0]["url"] = json!("https://example.invalid/image");
    assert_eq!(
        texture(&loader.parse(&scene).unwrap(), "pixel").size(),
        (1, 1)
    );
}

#[test]
fn unsupported_urls_and_corrupt_data_are_explicit_image_errors() {
    for url in [
        "https://example.invalid/file",
        "data:image/png,%xz",
        "data:image/png,%89PNG",
        "data:image/avif,0000ftypavif",
    ] {
        let mut scene = document();
        scene["images"][0]["url"] = json!(url);
        assert!(
            matches!(ObjectLoader::new().parse(&scene), Err(Error::Image { .. })),
            "{url}"
        );
    }
}

#[test]
fn invalid_graph_reports_document_error_before_completion() {
    let dir = directory("object-invalid");
    let (manager, log) = logging_manager();
    let loader = ObjectLoader::new().with_manager(manager).set_path(&dir);
    let mut scene = document();
    scene["object"]["type"] = json!("Unsupported");
    scene["images"][0]["url"] = scene["images"][1]["url"].clone();
    for with_images in [true, false] {
        if !with_images {
            scene["images"] = json!([]);
            scene["textures"] = json!([]);
        }
        std::fs::write(dir.join("bad.json"), scene.to_string()).unwrap();
        assert!(matches!(loader.load("bad.json"), Err(Error::Object { .. })));
        let events = log.take();
        assert_eq!(events[0], json!(["error", "bad.json"]));
        assert_eq!(events.last(), Some(&json!(["load"])));
    }
}

#[test]
fn invalid_geometry_precedes_image_requests() {
    let mut scene = document();
    scene["geometries"] = json!([{"uuid":"bad","type":"InvalidGeometry"}]);
    let (manager, log) = logging_manager();
    assert!(matches!(
        ObjectLoader::new().with_manager(manager).parse(&scene),
        Err(Error::Object { .. })
    ));
    assert!(log.take().is_empty());
}

#[test]
fn internal_base64_padding_is_invalid() {
    let mut scene = document();
    scene["images"][0]["url"] = json!(scene["images"][1]["url"]
        .as_str()
        .unwrap()
        .replace("iVBO", "iVBO="));
    assert!(matches!(
        ObjectLoader::new().parse(&scene),
        Err(Error::Image { .. })
    ));
}

#[test]
fn invalid_inline_image_is_a_document_error_before_any_image_request() {
    let dir = directory("object-invalid-image");
    let mut scene = document();
    scene["images"][0]["url"] = json!({"type":"Uint8Array","width":1,"height":1,"data":[]});
    scene["images"][1]["url"] = json!("missing.png");
    std::fs::write(dir.join("bad.json"), scene.to_string()).unwrap();
    let (manager, log) = logging_manager();
    let loader = ObjectLoader::new().with_manager(manager).set_path(dir);
    assert!(matches!(loader.load("bad.json"), Err(Error::Object { .. })));
    let events = log.take();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0], json!(["error", "bad.json"]));
    assert_eq!(events[2], json!(["load"]));
}

#[cfg(unix)]
#[test]
fn native_scene_directory_and_literal_backslash_survive_resolution() {
    use std::os::unix::ffi::OsStrExt;
    let dir = directory("object-native").join(std::ffi::OsStr::from_bytes(b"scene-\xff"));
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = document();
    let name = r"file\grey.jpg";
    scene["images"][0]["url"] = json!(name);
    std::fs::write(
        dir.join(name),
        include_bytes!("../image_loaders/files/grey.jpg"),
    )
    .unwrap();
    std::fs::write(dir.join("scene.json"), scene.to_string()).unwrap();
    let loaded = ObjectLoader::new().load(dir.join("scene.json")).unwrap();
    assert_eq!(texture(&loaded, "first").size(), (45, 37));
}

#[test]
fn percent_encoded_jpeg_and_inline_pixels_keep_their_defaults() {
    use std::fmt::Write;
    let mut scene = document();
    let mut url = String::from("data:image/jpeg,");
    for byte in include_bytes!("../image_loaders/files/grey.jpg") {
        write!(url, "%{byte:02X}").unwrap();
    }
    scene["images"][0]["url"] = fixture()["input"]["images"][0]["url"].clone();
    scene["images"][1]["url"] = json!(url);
    let loaded = ObjectLoader::new().parse(&scene).unwrap();
    let inline = texture(&loaded, "first").borrow();
    assert!(!inline.flip_y && !inline.generate_mipmaps);
    assert_eq!(inline.min_filter, MinFilter::Nearest);
    assert_eq!(texture(&loaded, "third").size(), (45, 37));
}
