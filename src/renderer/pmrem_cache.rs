//! `PMREMNode._getPMREMFromTexture`: one filtered cube per renderer and source.

use super::pmrem::{allocate_target, cube_size_for, PmremGenerator, PmremSource};
use super::{Renderable, Renderer, VariantOwner};
use crate::materials::environment::{Environment, PmremHandle};
use crate::materials::MaterialKind;
use crate::nodes::{node::Type, tsl::uniform_value};
use crate::textures::CubeTexture;

pub(super) struct CachedPmrem {
    pub(super) owner: std::rc::Weak<()>,
    version: Option<u32>,
    generator: Option<Box<PmremGenerator>>,
    handle: PmremHandle,
}

fn filtered_cube(texture: CubeTexture) -> PmremHandle {
    PmremHandle {
        max_lod: uniform_value(Type::F32, vec![f64::from(texture.mip_level_count() - 1)]),
        texture,
        // A strong source here would defeat weak cache eviction.
        source: None,
    }
}

impl Renderer {
    pub(super) fn resolve_env_map(&mut self, item: &mut Renderable) {
        let m = &item.material;
        if !matches!(m.kind, MaterialKind::Standard | MaterialKind::Physical)
            || m.pmrem_env.is_some()
            || !m.lights
            || item.setup.lighting_disabled
        {
            return;
        }
        let source = if let Some(cube) = &m.env_map {
            PmremSource::Cube(cube.clone())
        } else if let Some(map) = &m.equirect_env_map {
            PmremSource::Equirectangular(map.clone())
        } else {
            return;
        };
        // SetupContext keys the program by the resolved cube. An unready map
        // still masks the scene environment, and is retried on the next render.
        item.setup.environment = self
            .pmrem_for(source, &mut item.variant_owner)
            .map(Environment::Pmrem);
    }

    fn pmrem_for(
        &mut self,
        source: PmremSource,
        variant: &mut Option<VariantOwner>,
    ) -> Option<PmremHandle> {
        let (id, owner, version, ready) = match &source {
            PmremSource::Cube(cube) => {
                let inner = cube.borrow();
                if inner.is_pmrem {
                    return Some(filtered_cube(cube.clone()));
                }
                (
                    cube.id(),
                    inner.pmrem.owner(),
                    inner.pmrem.version,
                    inner.images.len() >= 6,
                )
            }
            PmremSource::Equirectangular(map) => (
                map.id(),
                map.borrow().pmrem.owner(),
                map.pmrem_version(),
                map.size().1 > 0,
            ),
        };
        if self
            .pmrems
            .get(&id)
            .is_some_and(|entry| entry.owner.strong_count() == 0)
        {
            self.pmrems.remove(&id);
        }
        if !ready {
            return self.pmrems.get(&id).map(|entry| entry.handle.clone());
        }
        let entry = self.pmrems.entry(id);
        let allocate = || CachedPmrem {
            owner,
            version: None,
            generator: None,
            handle: filtered_cube(allocate_target(cube_size_for(source.requested_size()))),
        };
        let cached = entry.or_insert_with(allocate);
        // A still-visible material otherwise pins all previously bound cubes.
        variant.get_or_insert_with(|| VariantOwner::Pmrem(cached.owner.clone()));
        let handle = cached.handle.clone();
        if cached.version != Some(version) {
            let mut generator = cached.generator.take().unwrap_or_default();
            let mut renderer = self.reset_state();
            renderer.opaque = true;
            renderer.camera_layers = None;
            generator
                .from_texture(&mut renderer, &source, Some(handle.texture.clone()))
                .expect("three-rs: could not build the material environment");
            let cached = renderer.pmrems.get_mut(&id).expect("live source");
            cached.generator = Some(generator);
            cached.version = Some(version);
        }
        Some(handle)
    }
}
