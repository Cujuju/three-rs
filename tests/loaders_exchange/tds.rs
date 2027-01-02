use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use serde_json::{json, Value};
use three_rs::loaders::{Loader, LoaderSettings, LoadingManager, TdsLoader};
use three_rs::materials::{Blending, MeshBasicNodeMaterial, Side};
use three_rs::math::Color;
use three_rs::textures::Texture;
use three_rs::Error;

use crate::check;
use crate::describe::{materials, number, numbers, object};

/// The case's texture handler: notes the URL and makes a texture of nothing.
struct Recorder {
    settings: LoaderSettings,
    urls: Rc<RefCell<Vec<String>>>,
}

impl Loader for Recorder {
    type Output = Texture;

    fn settings(&self) -> &LoaderSettings {
        &self.settings
    }

    fn settings_mut(&mut self) -> &mut LoaderSettings {
        &mut self.settings
    }

    fn load(&self, url: &Path) -> Result<Texture, Error> {
        self.urls.borrow_mut().push(url.to_str().unwrap().into());
        Ok(Texture::new(1, 1, Some(vec![0; 4])))
    }
}

fn phong_material(m: &MeshBasicNodeMaterial) -> Value {
    let rgb = |c: Color| numbers(&[c.r, c.g, c.b]);
    let map = |texture: &Option<Texture>| {
        texture.as_ref().map(|texture| {
            let t = texture.borrow();
            numbers(&[t.offset.x, t.offset.y, t.repeat.x, t.repeat.y])
        })
    };
    json!({
        "color": rgb(m.color),
        "specular": rgb(m.specular),
        "shininess": number(m.shininess),
        "opacity": number(m.opacity),
        "transparent": m.transparent,
        "wireframe": m.wireframe,
        "doubleSide": m.side == Side::Double,
        "additive": m.blending == Blending::Additive,
        "maps": [map(&m.map), map(&m.bump_map), map(&m.alpha_map), map(&m.specular_map)],
    })
}

#[test]
fn tds_matches_three() {
    check("tds", |bytes, options, _| {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let manager = LoadingManager::new();
        manager.add_handler(
            |_| true,
            Recorder {
                settings: LoaderSettings::default(),
                urls: requests.clone(),
            },
        );
        let mut loader = TdsLoader::with_manager(manager);
        if let Some(path) = options["resourcePath"].as_str() {
            loader.set_resource_path(path);
        }
        let group = loader.parse(bytes, "base/")?;
        let mut want = object(&group);
        for (child, want) in group
            .children()
            .iter()
            .zip(want["children"].as_array_mut().unwrap())
        {
            let child = child.borrow();
            want["rotation"] = numbers(&child.rotation.to_array());
            want["materials"] = materials(&child).map(phong_material).collect();
        }
        let requests = requests.borrow();
        Ok(json!({ "group": want, "requests": *requests }))
    });
}
