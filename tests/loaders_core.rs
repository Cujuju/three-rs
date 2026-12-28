//! `Loader`, `LoadingManager`, `Cache`, `LoaderUtils`, `DataTextureLoader`,
//! `AnimationLoader` and `BufferGeometryLoader` against three.js itself.
//!
//! `tools/loaders_reference.mjs` runs three r187dev's own classes under node;
//! its output, which holds the inputs too, is committed as
//! `tests/fixtures/loaders/three_r187dev.json`. The tests that name a QUnit
//! module are ports of `three.js/test/unit/src/loaders`. No GPU.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::core::{BufferGeometry, GpuType, Usage};
use three_rs::loaders::{
    cache, default_loading_manager, loader_utils, AbortController, AnimationLoader,
    BufferGeometryLoader, ConfigureLoader, CubeTextureLoader, DataTextureLoader, FontLoader,
    GltfLoader, HdrCubeTextureLoader, HdrLoader, Ktx2Loader, Loader, LoaderBase, LoadingManager,
    LutCubeLoader, LutImageLoader, ObjLoader, TexData, TexelData, TextureLoader,
};
use three_rs::math::ColorSpace;
use three_rs::textures::{Image, MinFilter, TextureFilter, Wrapping};
use three_rs::Error;

fn reference() -> Value {
    serde_json::from_str(include_str!("fixtures/loaders/three_r187dev.json")).unwrap()
}

fn rows<'a>(reference: &'a Value, key: &str) -> &'a [Value] {
    reference[key].as_array().unwrap()
}

/// A directory of this test's own, holding the reference's files.
fn write_files(name: &str, reference: &Value) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, bytes) in reference["files"].as_object().unwrap() {
        let bytes: Vec<u8> = serde_json::from_value(bytes.clone()).unwrap();
        std::fs::write(dir.join(file), bytes).unwrap();
    }
    dir
}

type Log = Rc<RefCell<Vec<Value>>>;

/// A manager that logs every callback as the reference does, with `dir` as
/// `dir`.
fn logging_manager(dir: &Path) -> (LoadingManager, Log) {
    let manager = LoadingManager::new();
    let log = log_into(&manager, dir);
    (manager, log)
}

fn fixture_url(dir: &Path) -> String {
    dir.to_str()
        .unwrap()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

fn log_into(manager: &LoadingManager, dir: &Path) -> Log {
    let log = Log::default();
    let dir = fixture_url(dir);
    let name = move |url: &str| url.replace(&dir, "dir");
    let (sink, short) = (log.clone(), name.clone());
    manager.set_on_start(move |url, loaded, total| {
        sink.borrow_mut()
            .push(json!(["start", short(url), loaded, total]));
    });
    let (sink, short) = (log.clone(), name.clone());
    manager.set_on_progress(move |url, loaded, total| {
        sink.borrow_mut()
            .push(json!(["progress", short(url), loaded, total]));
    });
    let sink = log.clone();
    manager.set_on_error(move |url| sink.borrow_mut().push(json!(["error", name(url)])));
    let sink = log.clone();
    manager.set_on_load(move || sink.borrow_mut().push(json!(["load"])));
    log
}

fn load_with<L: Loader>(loader: L, manager: &LoadingManager, dir: &Path, url: &Value) -> bool {
    loader
        .with_manager(manager.clone())
        .set_path(dir)
        .load_any(Path::new(url.as_str().unwrap()))
        .is_ok()
}

fn six_urls(url: &Value) -> [String; 6] {
    serde_json::from_value(url.clone()).unwrap()
}

fn load(name: &str, manager: &LoadingManager, dir: &Path, url: &Value) -> bool {
    match name {
        "AnimationLoader" => load_with(AnimationLoader::new(), manager, dir, url),
        "BufferGeometryLoader" => {
            load_with(BufferGeometryLoader::new().configured(), manager, dir, url)
        }
        "FontLoader" => load_with(FontLoader::new().configured(), manager, dir, url),
        "HDRLoader" => load_with(HdrLoader::new(), manager, dir, url),
        "LUTCubeLoader" => load_with(LutCubeLoader::new(), manager, dir, url),
        "OBJLoader" => load_with(ObjLoader::new().configured(), manager, dir, url),
        "TextureLoader" => load_with(TextureLoader::new().configured(), manager, dir, url),
        "CubeTextureLoader" => CubeTextureLoader::new()
            .with_manager(manager.clone())
            .set_path(dir)
            .load(six_urls(url))
            .is_ok(),
        "HDRCubeTextureLoader" => HdrCubeTextureLoader::new()
            .with_manager(manager.clone())
            .set_path(dir)
            .load(six_urls(url))
            .is_ok(),
        other => panic!("no loader {other}"),
    }
}

/// Every manager callback, in three's order with three's arguments.
#[test]
fn events_match_three() {
    let reference = reference();
    let dir = write_files("loaders_core_events", &reference);
    for scenario in rows(&reference, "events") {
        let name = scenario["loader"].as_str().unwrap();
        let options = &scenario["options"];
        let label = format!("{name} {} {options}", scenario["urls"]);
        let (manager, log) = logging_manager(&dir);

        if let Some(modifier) = options["modifier"].as_array() {
            let [from, to] = [0, 1].map(|i| modifier[i].as_str().unwrap().to_string());
            manager.set_url_modifier(move |url| url.replace(&from, &to));
        }
        if options["abort"] == "start" {
            let (sink, aborted) = (log.clone(), Cell::new(false));
            let (weak_dir, handle) = (fixture_url(&dir), manager.clone());
            manager.set_on_start(move |url, loaded, total| {
                let url = url.replace(&weak_dir, "dir");
                sink.borrow_mut().push(json!(["start", url, loaded, total]));
                if !aborted.replace(true) {
                    handle.abort();
                }
            });
        }
        cache::set_enabled(options["cache"] == true);
        for (url, result) in std::iter::zip(rows(scenario, "urls"), rows(scenario, "results")) {
            let loaded = load(name, &manager, &dir, url);
            assert_eq!(loaded, result == "loaded", "{label}: {url}");
        }
        cache::clear();
        cache::set_enabled(false);

        let log = log.borrow().clone();
        let expected = rows(scenario, "log").to_vec();
        if name.contains("Cube") && name != "LUTCubeLoader" {
            // Faces finish in any order in a browser, so an error's place among
            // the other faces' events is not fixed.
            let split = |log: Vec<Value>| -> (Vec<_>, Vec<_>) {
                log.into_iter().partition(|event| event[0] == "error")
            };
            assert_eq!(split(log), split(expected), "{label}");
        } else {
            assert_eq!(log, expected, "{label}");
        }
        manager.clear_callbacks();
    }
}

#[test]
fn a_cached_file_is_not_read_again() {
    let reference = reference();
    let dir = write_files("loaders_core_cache", &reference);
    let (clips, image) = (dir.join("clips.json"), dir.join("image.png"));
    cache::set_enabled(true);
    AnimationLoader::new().load(&clips).unwrap();
    let first = TextureLoader::new().load(&image).unwrap();
    std::fs::remove_file(&clips).unwrap();
    std::fs::remove_file(&image).unwrap();
    assert_eq!(AnimationLoader::new().load(&clips).unwrap().len(), 1);
    let second = TextureLoader::new().load(&image).unwrap();
    assert_eq!(first.borrow().data, second.borrow().data);
    assert_ne!(first.id(), second.id());

    cache::add("file:host.json", Rc::new("[]".to_string()));
    assert!(AnimationLoader::new().load("host.json").unwrap().is_empty());

    cache::set_enabled(false);
    assert!(AnimationLoader::new().load(&clips).is_err());
    cache::clear();
}

#[test]
fn native_files_use_url_separators_in_the_manager_and_cache() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("loaders_core_separators");
    let nested = dir.join("nested");
    std::fs::create_dir_all(&nested).unwrap();
    let file = if cfg!(unix) { r"a\b.json" } else { "a.json" };
    let dir = dir.canonicalize().unwrap();
    std::fs::write(nested.join(file), "[]").unwrap();
    let expected = format!("{}/nested/{file}", fixture_url(&dir));
    let manager = LoadingManager::new();
    let original = format!("{}/nested/alias.json", fixture_url(&dir));
    manager.set_url_modifier(move |input| {
        assert_eq!(input, original);
        input.replace("alias.json", file)
    });
    let url = expected.clone();
    manager.set_on_progress(move |input, _, _| assert_eq!(input, url));
    cache::set_enabled(true);
    AnimationLoader::new()
        .with_manager(manager)
        .load(dir.join("nested").join("alias.json"))
        .unwrap();
    assert!(cache::get::<Vec<u8>>(&format!("file:{expected}")).is_some());
    cache::clear();
    cache::set_enabled(false);
}

/// QUnit `Loaders/Cache`, and `isBlobURL()`.
#[test]
fn cache_matches_three() {
    assert!(!cache::enabled());
    cache::add("key", Rc::new(1));
    cache::set_enabled(true);
    assert!(cache::get::<i32>("key").is_none(), "added while disabled");

    for row in rows(&reference(), "blob_keys") {
        let key = row[0].as_str().unwrap();
        cache::add(key, Rc::new(1));
        assert_eq!(cache::get::<i32>(key).is_some(), row[1], "{key}");
    }

    cache::add("key", Rc::new(1));
    assert!(cache::get::<String>("key").is_none(), "another type");
    cache::set_enabled(false);
    assert!(cache::get::<i32>("key").is_none());
    cache::set_enabled(true);
    assert!(
        cache::get::<i32>("key").is_some(),
        "disabling keeps entries"
    );
    cache::remove("key");
    assert!(cache::get::<i32>("key").is_none());
    cache::clear();
    assert!(cache::get::<i32>("plain").is_none());
    cache::set_enabled(false);
}

/// QUnit `Loaders/LoaderUtils`, and more of both functions.
#[test]
fn loader_utils_match_three() {
    let reference = reference();
    for row in rows(&reference, "extract_url_base") {
        let url = row[0].as_str().unwrap();
        assert_eq!(loader_utils::extract_url_base(url), row[1], "{url:?}");
    }
    for row in rows(&reference, "resolve_url") {
        let [url, path] = [0, 1].map(|i| row[i].as_str().unwrap());
        assert_eq!(loader_utils::resolve_url(url, path), row[2], "{row}");
    }
}

/// QUnit `Loaders/Loader`.
#[test]
fn loader_defaults() {
    let mut loader = AnimationLoader::new();
    let base = loader.base();
    assert!(base.manager.ptr_eq(&default_loading_manager()));
    assert_eq!(base.cross_origin, "anonymous");
    assert!(!base.with_credentials);
    assert_eq!(base.path, Path::new(""));
    assert_eq!(base.resource_path, Path::new(""));
    assert!(base.request_header.is_empty());

    let manager = LoadingManager::new();
    let header = [("a".to_string(), "b".to_string())].into();
    loader = loader
        .with_manager(manager.clone())
        .set_cross_origin("use-credentials")
        .set_with_credentials(true)
        .set_path("p")
        .set_resource_path("r")
        .set_request_header(header);
    let base = loader.base();
    assert!(base.manager.ptr_eq(&manager));
    assert_eq!(base.cross_origin, "use-credentials");
    assert!(base.with_credentials);
    assert_eq!(base.path, Path::new("p"));
    assert_eq!(base.resource_path, Path::new("r"));
    assert_eq!(base.request_header["a"], "b");
}

/// The loaders that were public values before `Loader` still are, and load
/// through the default manager; `configured()` loads through another. Either
/// way each callback fires once per load.
#[test]
fn plain_loader_values_report_once() {
    fn check<L: ConfigureLoader>(
        plain: Result<L::Output, Error>,
        loader: L,
        name: &str,
        dir: &Path,
        default_log: &Log,
    ) {
        let once = json!([
            ["start", format!("dir/{name}"), 0, 1],
            ["progress", format!("dir/{name}"), 1, 1],
            ["load"],
        ]);
        plain.unwrap();
        // The default manager's counts run on from other loads.
        let kinds = |log: &Value| -> Vec<Value> {
            let events = log.as_array().unwrap();
            events.iter().map(|event| event[0].clone()).collect()
        };
        assert_eq!(kinds(&json!(default_log.take())), kinds(&once), "{name}");

        let (manager, log) = logging_manager(dir);
        let configured = loader
            .configured()
            .with_manager(manager.clone())
            .set_path(dir);
        configured.load(name).unwrap();
        assert_eq!(json!(log.take()), once, "{name}");
        assert_eq!(json!(default_log.take()), json!([]), "{name}");
        manager.clear_callbacks();
    }

    let reference = reference();
    let dir = write_files("loaders_core_plain", &reference);
    let default_manager = default_loading_manager();
    let log = log_into(&default_manager, &dir);

    let image = dir.join("image.png");
    check(
        TextureLoader.load(&image),
        TextureLoader,
        "image.png",
        &dir,
        &log,
    );
    let geometry = dir.join("geometry.json");
    check(
        BufferGeometryLoader.load(geometry),
        BufferGeometryLoader,
        "geometry.json",
        &dir,
        &log,
    );
    let font = dir.join("geometry.json"); // Any JSON is a font until it is drawn.
    check(
        FontLoader.load(font),
        FontLoader,
        "geometry.json",
        &dir,
        &log,
    );
    let obj = dir.join("model.obj");
    check(ObjLoader.load(obj), ObjLoader, "model.obj", &dir, &log);
    for flip in [false, true] {
        let loader = LutImageLoader { flip };
        check(
            loader.load(&image),
            LutImageLoader { flip },
            "image.png",
            &dir,
            &log,
        );
    }
    default_manager.clear_callbacks();
}

/// QUnit `addHandler/getHandler/removeHandler`.
#[test]
fn manager_handlers() {
    let reference = reference();
    let dir = write_files("loaders_core_handlers", &reference);
    let manager = LoadingManager::new();
    let loader: Rc<dyn Loader> = Rc::new(AnimationLoader::new());
    let is_jpg = |file: &str| file.to_lowercase().ends_with(".jpg");
    let id = manager.add_handler(is_jpg, loader.clone());
    assert!(Rc::ptr_eq(
        &manager.get_handler("foo.jpg").unwrap(),
        &loader
    ));
    assert!(manager.get_handler("foo.jpg.png").is_none());
    assert!(manager.get_handler("foo.jpeg").is_none());

    let second: Rc<dyn Loader> = Rc::new(TextureLoader::new().configured());
    manager.add_handler(is_jpg, second.clone());
    assert!(Rc::ptr_eq(
        &manager.get_handler("foo.jpg").unwrap(),
        &loader
    ));
    manager.remove_handler(id).remove_handler(id);
    assert!(Rc::ptr_eq(
        &manager.get_handler("foo.jpg").unwrap(),
        &second
    ));

    // A handler's loader is used without knowing its type.
    let loaded: Box<dyn Any> = loader.load_any(&dir.join("clips.json")).unwrap();
    let clips = loaded
        .downcast::<Vec<three_rs::animation::AnimationClip>>()
        .unwrap();
    assert_eq!(clips[0].name, "spin");
}

/// QUnit `abortController - lazy instantiation`, `abort() - aborts controller
/// and resets` and `abortController - recreation after abort`.
#[test]
fn manager_abort_controller() {
    let manager = LoadingManager::new();
    let first: AbortController = manager.abort_controller();
    assert!(first.ptr_eq(&manager.abort_controller()));
    assert!(!first.signal().aborted());
    manager.abort();
    assert!(first.signal().aborted());
    let second = manager.abort_controller();
    assert!(!second.ptr_eq(&first));
    assert!(!second.signal().aborted());
}

#[test]
fn an_abort_reaches_every_started_file() {
    let reference = reference();
    let dir = write_files("loaders_core_abort", &reference);
    let (manager, log) = logging_manager(&dir);
    let handle = manager.clone();
    manager.set_on_start(move |_, _, _| {
        handle.abort();
    });
    let loader = CubeTextureLoader::new()
        .with_manager(manager.clone())
        .set_path(&dir);
    // The first face started before the abort, the others after it.
    let error = loader.load(["image.png"; 6]).unwrap_err();
    assert!(matches!(error, Error::Aborted { .. }), "{error}");
    let errors = |log: &Log| log.borrow().iter().filter(|e| e[0] == "error").count();
    assert_eq!(errors(&log), 1);
    assert_eq!(log.borrow().last().unwrap(), &json!(["load"]));
    manager.clear_callbacks();
}

/// `resolveURL()`: NFC, then the modifier. A name that is not NFC on disk is
/// still found, unless a modifier chose the path.
#[test]
fn urls_are_normalized() {
    let (decomposed, composed) = ("cafe\u{301}.json", "caf\u{e9}.json");
    let manager = LoadingManager::new();
    assert_eq!(manager.resolve_url(decomposed), composed);

    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("loaders_core_nfc");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(decomposed), "[]").unwrap();
    let loader = AnimationLoader::new()
        .with_manager(manager.clone())
        .set_path(&dir);
    loader.load(decomposed).unwrap();

    let seen = Rc::new(RefCell::new(String::new()));
    let sink = seen.clone();
    manager.set_url_modifier(move |url| {
        *sink.borrow_mut() = url.to_string();
        "nowhere.json".to_string()
    });
    assert!(loader.load(decomposed).is_err());
    assert!(seen.borrow().ends_with(composed));
    manager.clear_url_modifier();
    loader.load(decomposed).unwrap();
}

#[test]
fn callbacks_may_use_the_manager() {
    let manager = LoadingManager::new();
    let (handle, loads) = (manager.clone(), Rc::new(Cell::new(0)));
    let count = loads.clone();
    manager.set_on_load(move || {
        count.set(count.get() + 1);
        if count.get() == 1 {
            // A second batch, and a callback replaced from inside itself.
            handle.item_start("b");
            handle.item_end("b");
            let count = count.clone();
            handle.set_on_load(move || count.set(count.get() + 10));
        }
    });
    manager.item_start("a");
    manager.item_end("a");
    assert_eq!(loads.get(), 2);
    manager.item_start("c");
    manager.item_end("c");
    assert_eq!(loads.get(), 12);
    manager.clear_callbacks();
}

#[test]
fn a_load_inside_on_progress_finishes_the_batch_once() {
    let manager = LoadingManager::new();
    let (handle, nested, loads) = (manager.clone(), Cell::new(false), Rc::new(Cell::new(0)));
    manager.set_on_progress(move |_, _, _| {
        if !nested.replace(true) {
            handle.item_start("b");
            handle.item_end("b");
        }
    });
    let count = loads.clone();
    manager.set_on_load(move || count.set(count.get() + 1));
    manager.item_start("a");
    manager.item_end("a");
    assert_eq!(loads.get(), 1);
    manager.clear_callbacks();
}

fn wrapping(value: &Value) -> Option<Wrapping> {
    Some(match value.as_u64()? {
        1000 => Wrapping::Repeat,
        1001 => Wrapping::ClampToEdge,
        1002 => Wrapping::MirroredRepeat,
        other => panic!("wrapping {other}"),
    })
}

fn mag_filter(value: &Value) -> Option<TextureFilter> {
    Some(match value.as_u64()? {
        1003 => TextureFilter::Nearest,
        1006 => TextureFilter::Linear,
        other => panic!("magFilter {other}"),
    })
}

fn min_filter(value: &Value) -> Option<MinFilter> {
    Some(match value.as_u64()? {
        1003 => MinFilter::Nearest,
        1006 => MinFilter::Linear,
        1008 => MinFilter::LinearMipmapLinear,
        other => panic!("minFilter {other}"),
    })
}

fn color_space(value: &Value) -> Option<ColorSpace> {
    Some(match value.as_str()? {
        "" => ColorSpace::NoColorSpace,
        "srgb-linear" => ColorSpace::LinearSrgb,
        other => panic!("colorSpace {other}"),
    })
}

/// A subclass whose `parse()` returns one texel with the reference's settings.
struct TexelLoader {
    base: LoaderBase,
    settings: Value,
}

impl Loader for TexelLoader {
    fn base(&self) -> &LoaderBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut LoaderBase {
        &mut self.base
    }

    fn load_any(&self, url: &Path) -> Result<Box<dyn Any>, Error> {
        Ok(Box::new(self.load_data_texture(url)?))
    }
}

impl DataTextureLoader for TexelLoader {
    fn parse_tex_data(&self, buffer: &[u8]) -> Result<TexData, Error> {
        let settings = &self.settings;
        let level = || Image {
            width: 1,
            height: 1,
            data: buffer.to_vec(),
        };
        Ok(TexData {
            wrap_s: wrapping(&settings["wrapS"]),
            wrap_t: wrapping(&settings["wrapT"]),
            mag_filter: mag_filter(&settings["magFilter"]),
            min_filter: min_filter(&settings["minFilter"]),
            anisotropy: settings["anisotropy"].as_u64().map(|v| v as u16),
            color_space: color_space(&settings["colorSpace"]),
            flip_y: settings["flipY"].as_bool(),
            generate_mipmaps: settings["generateMipmaps"].as_bool(),
            mipmaps: settings["mipmaps"].as_bool().map(|_| vec![level()]),
            mipmap_count: settings["mipmapCount"].as_u64().map(|v| v as u32),
            ..TexData::new(1, 1, TexelData::Rgba8(buffer.to_vec()))
        })
    }
}

#[test]
fn data_textures_match_three() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let file = dir.join("loaders_core_texel.bin");
    std::fs::write(&file, [1, 2, 3, 4]).unwrap();
    for row in rows(&reference(), "tex_data") {
        let loader = TexelLoader {
            base: LoaderBase::default(),
            settings: row[0].clone(),
        };
        let expected = &row[1];
        for texture in [
            loader.create_data_texture(&[1, 2, 3, 4]).unwrap(),
            loader.load_data_texture(&file).unwrap(),
        ] {
            assert_ne!(texture.version(), 0, "{row}");
            let texture = texture.borrow();
            assert_eq!(Some(texture.wrap_s), wrapping(&expected["wrapS"]), "{row}");
            assert_eq!(Some(texture.wrap_t), wrapping(&expected["wrapT"]), "{row}");
            assert_eq!(
                Some(texture.mag_filter),
                mag_filter(&expected["magFilter"]),
                "{row}"
            );
            assert_eq!(
                Some(texture.min_filter),
                min_filter(&expected["minFilter"]),
                "{row}"
            );
            assert_eq!(
                u64::from(texture.anisotropy),
                expected["anisotropy"],
                "{row}"
            );
            assert_eq!(
                Some(texture.color_space),
                color_space(&expected["colorSpace"]),
                "{row}"
            );
            assert_eq!(texture.flip_y, expected["flipY"], "{row}");
            assert_eq!(
                texture.generate_mipmaps, expected["generateMipmaps"],
                "{row}"
            );
            assert_eq!(texture.mipmaps.len() as u64, expected["mipmaps"], "{row}");
            assert_eq!(json!(texture.data), expected["data"], "{row}");
        }
    }
}

#[test]
fn every_texel_layout_makes_a_texture() {
    use wgpu::TextureFormat as Format;
    for (data, format) in [
        (TexelData::Rgba8(vec![0; 4]), Format::Rgba8Unorm),
        (TexelData::Rgba16Float(vec![0; 4]), Format::Rgba16Float),
        (TexelData::Rgba32Float(vec![0.0; 4]), Format::Rgba32Float),
        (TexelData::R8(vec![0]), Format::R8Unorm),
        (TexelData::R16Float(vec![0]), Format::R16Float),
        (TexelData::R32Float(vec![0.0]), Format::R32Float),
    ] {
        let texture = TexData::new(1, 1, data).into_texture();
        assert_eq!(texture.format(), format);
        assert_eq!(texture.borrow().mag_filter, TextureFilter::Linear);
        assert!(!texture.borrow().flip_y);
    }
}

#[test]
fn clips_match_three() {
    let reference = reference();
    let loader = AnimationLoader::new();
    let clips = loader.parse(&reference["clips"]["json"]).unwrap();
    let parsed: Vec<Value> = clips.iter().map(|clip| clip.to_json()).collect();
    for (clip, expected) in std::iter::zip(&parsed, rows(&reference["clips"], "parsed")) {
        for key in ["name", "uuid", "blendMode", "userData"] {
            assert_eq!(clip[key], expected[key], "{key}");
        }
        assert_eq!(clip["duration"].as_f64(), expected["duration"].as_f64());
        let track = (&clip["tracks"][0], &expected["tracks"][0]);
        assert_eq!(track.0["name"], track.1["name"]);
        assert_eq!(track.0["type"], track.1["type"]);
        assert_eq!(numbers(&track.0["times"]), numbers(&track.1["times"]));
        assert_eq!(numbers(&track.0["values"]), numbers(&track.1["values"]));
    }
    assert_eq!(parsed.len(), 2);
    assert!(loader.parse(&json!({})).unwrap().is_empty());
    let unknown =
        json!([{ "tracks": [{ "name": ".x", "type": "nope", "times": [0], "values": [0] }] }]);
    assert!(loader.parse(&unknown).is_err());
}

fn numbers(value: &Value) -> Vec<f64> {
    let values = value.as_array().unwrap();
    values.iter().map(|v| v.as_f64().unwrap()).collect()
}

#[test]
fn geometry_fields_match_three() {
    for row in rows(&reference(), "geometry") {
        let expected = &row[1];
        let geometry = BufferGeometryLoader::new().parse(&row[0]).unwrap();
        // A clone keeps every field `BufferGeometry.copy()` does.
        for geometry in [&geometry, &geometry.clone()] {
            assert_geometry(geometry, expected);
        }
    }
}

fn assert_geometry(geometry: &BufferGeometry, expected: &Value) {
    assert_eq!(geometry.name, expected["name"]);
    assert_eq!(json!(geometry.user_data), expected["userData"]);
    let all = (expected["instanceCount"] == "Infinity").then_some(BufferGeometry::ALL_INSTANCES);
    assert_eq!(geometry.instance_count, all);

    let index = geometry.index.as_ref().unwrap();
    let index: Vec<f64> = (0..index.count()).map(|i| index.get_x(i)).collect();
    assert_eq!(index, numbers(&expected["index"]));
    let groups: Vec<_> = geometry
        .groups
        .iter()
        .map(|group| json!([group.start, group.count, group.material_index]))
        .collect();
    assert_eq!(json!(groups), expected["groups"]);
    let sphere = geometry.bounding_sphere.map(|sphere| {
        let center = sphere.center;
        vec![center.x, center.y, center.z, sphere.radius]
    });
    let expected_sphere = &expected["boundingSphere"];
    assert_eq!(
        sphere,
        (!expected_sphere.is_null()).then(|| numbers(expected_sphere))
    );

    let attributes = expected["attributes"].as_object().unwrap();
    assert_eq!(geometry.attributes().count(), attributes.len());
    for (key, expected) in attributes {
        let attribute = geometry.get_attribute(key).unwrap();
        assert_eq!(attribute.name, expected["name"], "{key}");
        let usage = attribute.data_buffer().map_or(attribute.usage, |b| b.usage);
        let number = |value: &Value| value.as_u64().unwrap() as u32;
        assert_eq!(Usage::from_number(number(&expected["usage"])), Some(usage));
        assert_eq!(
            GpuType::from_number(number(&expected["gpuType"])),
            Some(attribute.gpu_type)
        );
        assert_eq!(attribute.is_instanced(), expected["instanced"], "{key}");
        let items: Vec<f64> = (0..attribute.count())
            .flat_map(|i| (0..attribute.item_size).map(move |c| attribute.get_component(i, c)))
            .collect();
        assert_eq!(items, numbers(&expected["items"]), "{key}");
    }
}

#[test]
fn a_loaded_sphere_follows_a_transform() {
    let json = json!({ "data": {
        "attributes": { "position": {
            "itemSize": 3, "type": "Float32Array", "array": [-1, 0, 0, 1, 0, 0], "normalized": false,
        } },
        "boundingSphere": { "center": [0, 0, 0], "radius": 1 },
    } });
    let mut geometry = BufferGeometryLoader::new().parse(&json).unwrap();
    geometry.scale(10.0, 10.0, 10.0);
    assert_eq!(geometry.bounding_sphere.unwrap().radius, 10.0);
    assert_eq!(geometry.compute_bounding_sphere().unwrap().radius, 10.0);
}

#[test]
fn unknown_geometry_constants_are_refused() {
    for field in ["usage", "gpuType"] {
        let mut attribute = json!({ "itemSize": 1, "type": "Float32Array", "array": [0] });
        attribute[field] = json!(1);
        let json = json!({ "data": { "attributes": { "a": attribute } } });
        let error = BufferGeometryLoader::new().parse(&json).unwrap_err();
        assert!(error.to_string().contains(field), "{error}");
    }
}

/// `GLTFLoader.load()`: an outer item keeps `onLoad` for the finished model,
/// `resourcePath` finds the named files, and a failure is reported.
#[test]
fn gltf_reports_every_file() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("loaders_core_gltf");
    std::fs::create_dir_all(dir.join("shared")).unwrap();
    let gltf = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [] }],
        "buffers": [{ "uri": "a.bin", "byteLength": 4 }],
        "images": [{ "uri": "missing.png" }],
    });
    std::fs::write(dir.join("model.gltf"), gltf.to_string()).unwrap();
    std::fs::write(dir.join("shared/a.bin"), [0; 4]).unwrap();

    let (manager, log) = logging_manager(&dir);
    let mut base = LoaderBase::new(manager.clone());
    base.path = dir.clone();
    base.resource_path = dir.join("shared");
    GltfLoader::load_with("model.gltf", &base, &Ktx2Loader::new()).unwrap();
    assert_eq!(
        json!(log.take()),
        json!([
            ["start", "model.gltf", 0, 1],
            ["progress", "dir/model.gltf", 1, 2],
            ["progress", "dir/shared/a.bin", 2, 3],
            ["error", "dir/shared/missing.png"],
            ["progress", "dir/shared/missing.png", 3, 4],
            ["progress", "model.gltf", 4, 4],
            ["load"],
        ])
    );

    base.resource_path = PathBuf::new();
    assert!(GltfLoader::load_with("model.gltf", &base, &Ktx2Loader::new()).is_err());
    let log = log.take();
    assert!(log.contains(&json!(["error", "dir/a.bin"])));
    assert!(log.contains(&json!(["error", "model.gltf"])));
    assert_eq!(log.last().unwrap(), &json!(["load"]));
    manager.clear_callbacks();
}

#[test]
fn gltf_keeps_absolute_urls() {
    const URL: &str = "https://example.com/a.bin";
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("loaders_core_gltf_absolute");
    std::fs::create_dir_all(&dir).unwrap();
    let gltf = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [] }],
        "buffers": [{ "uri": URL, "byteLength": 4 }],
    });
    std::fs::write(dir.join("model.gltf"), gltf.to_string()).unwrap();
    std::fs::write(dir.join("local.bin"), [0; 4]).unwrap();

    let manager = LoadingManager::new();
    let local = dir.join("local.bin").to_str().unwrap().to_string();
    manager.set_url_modifier(move |url| match url {
        URL => local.clone(),
        url => url.to_string(),
    });
    let mut base = LoaderBase::new(manager);
    base.path = dir;
    GltfLoader::load_with("model.gltf", &base, &Ktx2Loader::new()).unwrap();
}

#[test]
fn image_files_report_once_under_the_resolved_url() {
    use three_rs::loaders::{
        CompressedTextureLoader, DdsLoader, ExrLoader, IesLoader, KtxLoader, PvrLoader, TgaLoader,
        TiffLoader,
    };

    fn check<L: Loader>(loader: L, dir: &Path, file: &str, load: impl Fn(&L, &Path) -> bool) {
        let (manager, log) = logging_manager(dir);
        let resolved = format!("dir/{file}");
        let alias = format!("{}/nested/alias", fixture_url(dir));
        let target = format!("{}/{file}", fixture_url(dir));
        manager.set_url_modifier(move |url| {
            if url == alias {
                target.clone()
            } else {
                url.to_owned()
            }
        });
        let loader = loader.with_manager(manager).set_path(dir);
        assert!(load(&loader, &Path::new("nested").join("alias")), "{file}");
        assert_eq!(
            json!(log.take()),
            json!([
                ["start", resolved, 0, 1],
                ["progress", resolved, 1, 1],
                ["load"]
            ])
        );
        assert!(
            !load(&loader, &Path::new("nested").join("missing")),
            "{file}"
        );
        assert_eq!(
            json!(log.take()),
            json!([
                ["start", "dir/nested/missing", 1, 2],
                ["error", "dir/nested/missing"],
                ["progress", "dir/nested/missing", 2, 2],
                ["load"]
            ])
        );
    }

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/image_loaders/files");
    fn load<L: Loader>(loader: &L, path: &Path) -> bool {
        loader.load_any(path).is_ok()
    }
    check(ExrLoader::new(), &dir, "zip.exr", load);
    check(TgaLoader::new(), &dir, "rgb24.tga", load);
    check(TiffLoader::new(), &dir, "lzw.tif", load);
    check(IesLoader::new(), &dir, "whole.ies", load);
    check(DdsLoader::new(), &dir, "etc1.dds", load);
    check(KtxLoader::new(), &dir, "cube_bc1.ktx", |l, p| {
        l.load_cubemap(p).is_ok()
    });
    // PVRTC can be decoded, but has no GPU format.
    let vendor = three_rs::testing::three_js_dir().join("examples/textures/compressed");
    check(PvrLoader::new(), &vendor, "disturb_2bpp_rgb.pvr", |l, p| {
        l.load_data(p).is_ok()
    });
}

#[test]
fn compressed_faces_finish_one_batch_even_after_a_failure() {
    use three_rs::loaders::{CompressedTextureLoader, DdsLoader};
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/image_loaders/files");
    for second in ["etc1.dds", "missing.dds", "rgb24.tga", "cube_dxt1_mip.dds"] {
        let (manager, log) = logging_manager(&dir);
        let loader = DdsLoader::new().with_manager(manager).set_path(&dir);
        let mut faces = ["etc1.dds"; 6];
        faces[1] = second;
        let success = second == faces[0];
        assert_eq!(loader.load_faces(faces).is_ok(), success);
        let mut expected = vec![json!(["start", "dir/etc1.dds", 0, 1])];
        for (index, file) in faces.iter().enumerate() {
            let url = format!("dir/{file}");
            if index == 1 && !success {
                expected.push(json!(["error", url]));
            }
            expected.push(json!(["progress", url, index + 1, faces.len()]));
        }
        expected.push(json!(["load"]));
        assert_eq!(log.take(), expected);
    }
}

#[test]
fn compressed_conversion_errors_precede_completion() {
    use three_rs::loaders::{CompressedTextureLoader, DdsLoader};
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/image_loaders/files");
    for (file, as_cube) in [("etc1.dds", true), ("cube_dxt1_mip.dds", false)] {
        let (manager, log) = logging_manager(&dir);
        let loader = DdsLoader::new().with_manager(manager).set_path(&dir);
        if as_cube {
            assert!(loader.load_cubemap(file).is_err());
        } else {
            assert!(loader.load(file).is_err());
        }
        let url = format!("dir/{file}");
        assert_eq!(
            json!(log.take()),
            json!([
                ["start", url, 0, 1],
                ["error", url],
                ["progress", url, 1, 1],
                ["load"]
            ])
        );
    }
}

#[test]
fn model_loaders_report_parse_errors_under_the_given_url() {
    use three_rs::loaders::{PcdLoader, PlyLoader, StlLoader};

    let dir = write_files("loaders_model_errors", &reference());
    std::fs::write(dir.join("bad.ply"), "ply\nproperty float x\nend_header\n").unwrap();
    let loaders: [Box<dyn Loader>; 3] = [
        Box::new(PcdLoader::new()),
        Box::new(PlyLoader::new()),
        Box::new(StlLoader::new()),
    ];
    for mut loader in loaders {
        let (manager, log) = logging_manager(&dir);
        manager.set_url_modifier(|url| url.replace("invalid.model", "bad.ply"));
        loader.base_mut().manager = manager;
        loader.base_mut().path = dir.clone();
        assert!(loader.load_any(Path::new("invalid.model")).is_err());
        assert_eq!(
            json!(log.take()),
            json!([
                ["start", "dir/bad.ply", 0, 1],
                ["error", "invalid.model"],
                ["progress", "dir/bad.ply", 1, 1],
                ["load"],
            ])
        );
    }
}

#[test]
fn material_library_and_obj_share_a_manager() {
    use three_rs::loaders::MtlLoader;

    let dir = write_files("loaders_materials", &reference());
    let library = dir.join("surface.mtl");
    std::fs::write(&library, "\u{feff}newmtl surface\nmap_Kd painted.png\n").unwrap();
    let (manager, log) = logging_manager(&dir);
    manager.set_url_modifier(|url| url.replace("painted.png", "image.png"));
    let mut materials = MtlLoader::new()
        .with_manager(manager.clone())
        .load(&library)
        .unwrap();
    let material = materials.create("surface").unwrap();
    assert!(material.map.unwrap().borrow().data.is_some());
    ObjLoader
        .set_materials(materials)
        .with_manager(manager)
        .set_path(&dir)
        .load("model.obj")
        .unwrap();
    let events = log.take();
    let files: Vec<_> = events
        .iter()
        .filter(|e| e[0] == "progress")
        .map(|e| e[1].as_str().unwrap())
        .collect();
    assert_eq!(files, ["dir/surface.mtl", "dir/image.png", "dir/model.obj"]);
    assert!(!events.iter().any(|e| e[0] == "error"));
}

#[test]
fn material_texture_handler_uses_resource_path() {
    use three_rs::loaders::MtlLoader;

    let dir = write_files("loaders_material_handler", &reference());
    let manager = LoadingManager::new();
    let (images, log) = logging_manager(&dir);
    images.set_url_modifier(|url| url.replace("height.custom", "image.png"));
    manager.add_handler(
        |url| url.ends_with("/height.custom"),
        Rc::new(TextureLoader.configured().with_manager(images)),
    );
    let mut materials = MtlLoader::new()
        .with_manager(manager)
        .set_resource_path(&dir)
        .parse("newmtl wall\ndisp -mm 0.25 2 height.custom", "unused/");
    let wall = materials.create("wall").unwrap();
    assert_eq!(wall.displacement_bias, 0.25);
    assert_eq!(wall.displacement_scale, 2.0);
    assert!(wall.displacement_map.is_some());
    assert_eq!(log.take()[1], json!(["progress", "dir/image.png", 1, 1]));
}

#[test]
fn xyz_reads_cached_text_through_the_manager() {
    use three_rs::loaders::XyzLoader;

    let (manager, log) = logging_manager(Path::new("virtual"));
    cache::set_enabled(true);
    cache::add("file:virtual/cloud.xyz", Rc::new(String::from("1 2 3")));
    let cloud = XyzLoader::new()
        .with_manager(manager)
        .set_path("virtual")
        .load("cloud.xyz");
    cache::remove("file:virtual/cloud.xyz");
    cache::set_enabled(false);
    assert!(cloud.is_ok());
    assert_eq!(log.take()[1], json!(["progress", "dir/cloud.xyz", 1, 1]));
}

#[test]
fn material_ktx2_handler_keeps_the_loaded_texture() {
    use three_rs::loaders::MtlLoader;

    let dir = three_rs::testing::three_js_dir().join("examples/textures/ktx2");
    let manager = LoadingManager::new();
    manager.add_handler(|url| url.ends_with(".ktx2"), Rc::new(Ktx2Loader::new()));
    let mut materials = MtlLoader::new()
        .with_manager(manager)
        .parse("newmtl wall\nmap_Kd 2d_etc1s.ktx2", &dir);
    let texture = materials.create("wall").unwrap().map.unwrap();
    assert!(texture.size().0 > 1);
}

#[test]
fn material_missing_handler_image_preserves_the_material() {
    use three_rs::loaders::MtlLoader;

    let dir = write_files("loaders_material_missing", &reference());
    let manager = LoadingManager::new();
    let (images, log) = logging_manager(&dir);
    manager.add_handler(
        |url| url.ends_with(".png"),
        Rc::new(TextureLoader.configured().with_manager(images)),
    );
    let mut materials = MtlLoader::new()
        .with_manager(manager)
        .parse("newmtl wall\nmap_Kd missing.png", &dir);
    let texture = materials.create("wall").unwrap().map.unwrap();
    assert_eq!(texture.borrow().data, Some(vec![0; 4]));
    assert_eq!(log.take()[1], json!(["error", "dir/missing.png"]));
}

#[test]
fn material_subdirectory_uses_native_paths_under_a_canonical_base() {
    use three_rs::loaders::MtlLoader;

    let images = write_files("loaders_material_canonical/textures", &reference());
    let dir = images.parent().unwrap().canonicalize().unwrap();
    let (manager, log) = logging_manager(&dir);
    let mut materials = MtlLoader::new()
        .with_manager(manager)
        .parse("newmtl wall\nmap_Kd textures/image.png", &dir);
    materials.create("wall").unwrap();
    assert_eq!(
        log.take()[1],
        json!(["progress", "dir/textures/image.png", 1, 1])
    );
}

#[test]
fn exchange_parse_errors_follow_the_vendor_loader() {
    use three_rs::loaders::{Md2Loader, MddLoader};

    let dir = write_files("loaders_exchange_errors", &reference());
    std::fs::write(dir.join("empty"), []).unwrap();
    let (manager, log) = logging_manager(&dir);
    manager.set_url_modifier(|url| url.replace("alias", "empty"));
    assert!(Md2Loader
        .configured()
        .with_manager(manager.clone())
        .set_path(&dir)
        .load("alias")
        .is_err());
    assert_eq!(
        json!(log.take()),
        json!([
            ["start", "dir/empty", 0, 1],
            ["error", "alias"],
            ["progress", "dir/empty", 1, 1],
            ["load"]
        ])
    );
    assert!(MddLoader
        .configured()
        .with_manager(manager)
        .set_path(&dir)
        .load("alias")
        .is_err());
    assert_eq!(
        json!(log.take()),
        json!([
            ["start", "dir/empty", 1, 2],
            ["error", "dir/empty"],
            ["progress", "dir/empty", 2, 2],
            ["load"]
        ])
    );
}

fn write_fbx_scene(dir: &Path) {
    let cases: Value = serde_json::from_str(include_str!("exchange/fbx.json")).unwrap();
    let hex = cases["displacement"]["hex"].as_str().unwrap();
    let scene: Vec<_> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    std::fs::write(dir.join("scene.fbx"), scene).unwrap();
}

#[test]
fn fbx_textures_keep_canonical_verbatim_paths() {
    use three_rs::loaders::FbxLoader;

    let dir = write_files("loaders_fbx_canonical", &reference())
        .canonicalize()
        .unwrap();
    write_fbx_scene(&dir);
    std::fs::copy(dir.join("image.png"), dir.join("height.png")).unwrap();
    for identity in [false, true] {
        let (manager, log) = logging_manager(&dir);
        if identity {
            manager.set_url_modifier(str::to_owned);
        }
        FbxLoader::new()
            .with_manager(manager)
            .load(dir.join("scene.fbx"))
            .unwrap();
        assert_eq!(log.take()[1], json!(["progress", "dir/height.png", 1, 2]));
    }
}

#[test]
fn fbx_texture_handler_uses_extension_and_resource_path() {
    use three_rs::loaders::FbxLoader;

    let dir = write_files("loaders_fbx_handler", &reference());
    write_fbx_scene(&dir);
    let (manager, log) = logging_manager(&dir);
    let (images, textures) = logging_manager(&dir);
    images.set_url_modifier(|url| url.replace("maps/height.png", "image.png"));
    manager.add_handler(
        |key| key == ".png",
        Rc::new(TextureLoader.configured().with_manager(images)),
    );
    let scene = FbxLoader::new()
        .with_manager(manager)
        .set_path(&dir)
        .set_resource_path(dir.join("maps"))
        .load("scene.fbx")
        .unwrap();
    assert_eq!(log.take()[1], json!(["progress", "dir/scene.fbx", 1, 1]));
    assert_eq!(
        textures.take()[1],
        json!(["progress", "dir/image.png", 1, 1])
    );
    let mesh = scene.scene.children()[0].clone();
    assert!(mesh
        .borrow()
        .mesh()
        .unwrap()
        .material
        .as_ref()
        .unwrap()
        .displacement_map
        .is_some());
}
