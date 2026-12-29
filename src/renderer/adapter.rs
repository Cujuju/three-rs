use super::{Error, RendererParameters};

#[cfg(target_arch = "wasm32")]
pub(super) async fn pick_adapter(
    instance: &wgpu::Instance,
    parameters: RendererParameters,
) -> Result<wgpu::Adapter, Error> {
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: parameters.power_preference,
            ..Default::default()
        })
        .await
        .map_err(|_| Error::NoAdapter { wanted: None })
}

/// One per renderer would be the natural reading of three.js, and it is what
/// this did until it segfaulted ~1 run in 7 under a multi-threaded
/// `cargo test` (#258). The fault is in the Vulkan loader, not here: before
/// Vulkan-Loader 1.4.350 (KhronosGroup/Vulkan-Loader#1863, fixed by #1866),
/// `vkEnumeratePhysicalDevices` ends in `unload_drivers_without_physical_devices`,
/// which frees and unlinks driver entries from its instance while holding only
/// `loader_lock`; meanwhile `vkSetDebugUtilsObjectNameEXT` — which wgpu calls
/// for every labelled object whenever `InstanceFlags::DEBUG` is on, i.e. in
/// every debug build — walks *every* instance's driver list in
/// `loader_get_icd_and_device` under a different lock. So renderer A naming a
/// buffer while renderer B, on its own fresh instance, enumerates adapters reads
/// freed memory. Fedora 43 ships 1.4.341.
///
/// Enumerating once per process means the drivers without devices are dropped
/// once, before any device exists, and nothing ever frees a driver entry
/// another thread can be walking. It is also cheaper: a fresh instance loads
/// every ICD and layer again. What remains on the old loader is
/// `vkDestroyDevice` racing the same walk, whose window is a few
/// instructions; a loader at or past 1.4.350 closes both.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn shared_adapter(parameters: RendererParameters) -> Result<wgpu::Adapter, Error> {
    static INVENTORY: std::sync::OnceLock<(Vec<wgpu::Adapter>, Option<String>)> =
        std::sync::OnceLock::new();

    let (adapters, wanted) = INVENTORY.get_or_init(|| {
        let backends = wgpu::Instance::enabled_backend_features();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapters = pollster::block_on(instance.enumerate_adapters(backends));
        (adapters, std::env::var("THREE_RS_ADAPTER_NAME").ok())
    });
    select(adapters, parameters, wanted.as_deref())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) async fn pick_adapter(
    instance: &wgpu::Instance,
    parameters: RendererParameters,
) -> Result<wgpu::Adapter, Error> {
    let adapters = instance.enumerate_adapters(backends(parameters)).await;
    let wanted = std::env::var("THREE_RS_ADAPTER_NAME").ok();
    select(&adapters, parameters, wanted.as_deref())
}

#[cfg(not(target_arch = "wasm32"))]
fn backends(parameters: RendererParameters) -> wgpu::Backends {
    parameters.backend.map_or(super::BACKENDS, Into::into)
}

#[cfg(not(target_arch = "wasm32"))]
fn select(
    adapters: &[wgpu::Adapter],
    parameters: RendererParameters,
    wanted: Option<&str>,
) -> Result<wgpu::Adapter, Error> {
    let allowed = backends(parameters);
    adapters
        .iter()
        .filter_map(|adapter| {
            let info = adapter.get_info();
            if !allowed.contains(info.backend.into())
                || wanted.is_some_and(|name| !info.name.contains(name))
            {
                return None;
            }
            Some((rank(info.device_type, parameters.power_preference), adapter))
        })
        .min_by_key(|(priority, _)| *priority)
        .map(|(_, adapter)| adapter.clone())
        .ok_or_else(|| match (parameters.backend, wanted) {
            (Some(backend), None) => Error::NoBackendAdapter(backend),
            _ => Error::NoAdapter {
                wanted: wanted.map(str::to_owned),
            },
        })
}

#[cfg(not(target_arch = "wasm32"))]
fn rank(device: wgpu::DeviceType, power: wgpu::PowerPreference) -> (bool, bool) {
    use wgpu::DeviceType::{DiscreteGpu, IntegratedGpu};
    let preferred = if power == wgpu::PowerPreference::HighPerformance {
        DiscreteGpu
    } else {
        IntegratedGpu
    };
    (
        !matches!(device, IntegratedGpu | DiscreteGpu),
        device != preferred,
    )
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};
    use wgpu::PowerPreference::{HighPerformance, LowPower, None as Unspecified};

    #[test]
    fn power_preference_is_a_hint_with_hardware_first() {
        for preference in [Unspecified, LowPower] {
            assert!(rank(IntegratedGpu, preference) < rank(DiscreteGpu, preference));
            assert!(rank(DiscreteGpu, preference) < rank(Cpu, preference));
        }
        assert!(rank(DiscreteGpu, HighPerformance) < rank(IntegratedGpu, HighPerformance));
        assert!(rank(IntegratedGpu, HighPerformance) < rank(Cpu, HighPerformance));
    }
}
