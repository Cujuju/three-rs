use three_rs::{Error, Renderer, RendererParameters, BACKENDS};

#[test]
fn backend_is_required_per_renderer() {
    let mut parameters = RendererParameters::default();
    parameters.backend = Some(wgpu::Backend::BrowserWebGpu);
    assert!(matches!(
        Renderer::new(parameters),
        Err(Error::NoBackendAdapter(wgpu::Backend::BrowserWebGpu)
            | Error::NoAdapter { wanted: Some(_) })
    ));
    let renderer = Renderer::new(RendererParameters::default()).unwrap();
    let backend = renderer.adapter_info().backend;
    assert_eq!(BACKENDS, wgpu::Backends::from(backend));
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: backend.into(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    assert!(matches!(
        Renderer::with_instance(parameters, instance.clone()),
        Err(Error::NoBackendAdapter(wgpu::Backend::BrowserWebGpu)
            | Error::NoAdapter { wanted: Some(_) })
    ));
    parameters.backend = Some(backend);
    parameters.power_preference = wgpu::PowerPreference::HighPerformance;
    let explicit = Renderer::with_instance(parameters, instance).unwrap();
    assert_eq!(explicit.adapter_info().backend, backend);
}
