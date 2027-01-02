//! `RendererParameters::backend` and `power_preference`, through both of the
//! native constructors that pick an adapter.

use three_rs::{Error, Renderer, RendererParameters, BACKENDS};

type Constructor = fn(RendererParameters) -> Result<Renderer, Error>;

/// On an instance with every backend compiled in, so that the parameter and
/// not the instance is what picks.
fn on_an_instance(parameters: RendererParameters) -> Result<Renderer, Error> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    Renderer::with_instance(parameters, instance)
}

#[test]
fn a_renderer_is_on_the_backend_it_asks_for_or_none() {
    for new in [Renderer::new as Constructor, on_an_instance] {
        // A browser's, which no native build has.
        let missing = wgpu::Backend::BrowserWebGpu;
        let mut parameters = RendererParameters::default();
        parameters.backend = Some(missing);
        let error = new(parameters).err().expect("no such adapter");
        assert!(matches!(error, Error::NoBackendAdapter { backend } if backend == missing));
        assert_eq!(
            error.to_string(),
            format!("no GPU adapter on the {missing} backend")
        );

        // And a refusal is no one else's: the default is still there.
        let renderer = new(RendererParameters::default()).unwrap();
        let backend = renderer.adapter_info().backend;
        assert_eq!(wgpu::Backends::from(backend), BACKENDS);

        parameters.backend = Some(backend);
        parameters.power_preference = wgpu::PowerPreference::HighPerformance;
        let renderer = new(parameters).unwrap();
        assert_eq!(renderer.adapter_info().backend, backend);
    }
}
