use super::*;

// Synthetic roots are lexical only. The modifier always returns embedded bytes.
fn check_image_url(directory: &str, reference: &str, expected: &'static str) {
    let mut scene = fixture()["input"].take();
    scene["images"][0]["url"] = json!(reference);
    let png = document()["images"][1]["url"].as_str().unwrap().to_owned();
    let manager = LoadingManager::new();
    manager.set_url_modifier(move |url| {
        assert_eq!(url, expected);
        png.clone()
    });
    let loaded = ObjectLoader::new()
        .with_manager(manager)
        .set_resource_path(directory)
        .parse(&scene)
        .unwrap();
    assert_eq!(texture(&loaded, "pixel").size(), (1, 1));
}

#[test]
fn drive_and_unc_roots_resolve_lexically() {
    check_image_url("C:/", "map.png", "C:/map.png");
    check_image_url("assets", "D:/map.png", "D:/map.png");
    check_image_url("//host/share/", "map.png", "//host/share/map.png");
    check_image_url("assets", "//host/share/map.png", "//host/share/map.png");
    if cfg!(windows) {
        check_image_url(r"C:\", r"maps\sub/map.png", "C:/maps/sub/map.png");
        check_image_url(r"C:\assets", r"\map.png", "C:/map.png");
        check_image_url("assets", r"D:\maps/map.png", "D:/maps/map.png");
        check_image_url(
            r"\\host\share",
            r"maps\map.png",
            "//host/share/maps/map.png",
        );
        check_image_url("assets", r"\\host\share\map.png", "//host/share/map.png");
    }
}

#[test]
fn verbatim_drive_and_unc_paths_resolve_lexically() {
    check_image_url("assets", "//?/C:/maps/map.png", "//?/C:/maps/map.png");
    check_image_url(
        "assets",
        "//?/UNC/host/share/map.png",
        "//?/UNC/host/share/map.png",
    );
    if cfg!(windows) {
        check_image_url(r"\\?\C:\", "maps/map.png", "//?/C:/maps/map.png");
        check_image_url(
            r"\\?\UNC\host\share\",
            "maps/map.png",
            "//?/UNC/host/share/maps/map.png",
        );
        check_image_url(
            "assets",
            r"\\?\UNC\host\share\maps/map.png",
            "//?/UNC/host/share/maps/map.png",
        );
    }
}

#[test]
fn canonical_scene_and_resource_paths_round_trip_through_modifier() {
    let dir = directory("object-paths").canonicalize().unwrap();
    let maps = dir.join("maps");
    std::fs::create_dir_all(&maps).unwrap();
    std::fs::write(
        maps.join("grey.jpg"),
        include_bytes!("../image_loaders/files/grey.jpg"),
    )
    .unwrap();
    let base = dir
        .to_str()
        .unwrap()
        .replace(std::path::MAIN_SEPARATOR, "/");
    let scene_url = format!("{base}/scene.json");
    let image_url = format!("{base}/maps/grey.jpg");
    for (reference, override_path) in [("maps/grey.jpg", false), ("alias.jpg", true)] {
        let mut scene = fixture()["input"].take();
        scene["images"][0]["url"] = json!(reference);
        std::fs::write(dir.join("scene.json"), scene.to_string()).unwrap();
        let (manager, log) = logging_manager();
        let expected = if override_path {
            format!("{base}/maps/alias.jpg")
        } else {
            image_url.clone()
        };
        let scene_input = scene_url.clone();
        manager.set_url_modifier(move |url| {
            if url == scene_input {
                return url.to_owned();
            }
            assert_eq!(url, expected);
            url.replace("alias.jpg", "grey.jpg")
        });
        let mut loader = ObjectLoader::new().with_manager(manager);
        if override_path {
            loader = loader.set_resource_path(&maps);
        }
        let loaded = loader.load(dir.join("scene.json")).unwrap();
        assert_eq!(texture(&loaded, "pixel").size(), (45, 37));
        assert_eq!(
            json!(log.take()),
            json!([
                ["progress", scene_url, 1, 2],
                ["progress", image_url, 2, 2],
                ["load"]
            ])
        );
    }
}
