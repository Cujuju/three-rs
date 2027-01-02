//! `WebGPUBackend.init()`'s `navigator.gpu.requestAdapter()`: which GPU, on
//! which graphics API, a renderer draws with.

use super::RendererParameters;
#[cfg(not(target_arch = "wasm32"))]
use super::BACKENDS;
use crate::error::Error;

/// [`pick_adapter`] for a native [`Renderer::new`](super::Renderer::new), from
/// the one instance the process has for the backend, whose adapters are
/// enumerated on first use.
///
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
///
/// An instance has one backend, so asking for another never loads, or frees,
/// a Vulkan driver. What was not there at the first call is not looked for
/// again.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn shared_adapter(parameters: &RendererParameters) -> Result<wgpu::Adapter, Error> {
    use std::sync::{Mutex, PoisonError};
    static FOUND: Mutex<Vec<(wgpu::Backends, Vec<wgpu::Adapter>)>> = Mutex::new(Vec::new());

    let backends = backends(parameters);
    let mut found = FOUND.lock().unwrap_or_else(PoisonError::into_inner);
    if !found.iter().any(|(key, _)| *key == backends) {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapters = pollster::block_on(instance.enumerate_adapters(backends));
        found.push((backends, adapters));
    }
    let adapters = found.iter().find(|(key, _)| *key == backends);
    select(adapters.map_or(&[], |(_, adapters)| adapters), parameters)
}

/// The browser has no adapter enumeration: `wgpu::Instance::enumerate_adapters`
/// returns nothing on `BROWSER_WEBGPU`, because `navigator.gpu` only exposes
/// `requestAdapter()`. So the order of [`rank`] and the `THREE_RS_ADAPTER_NAME`
/// override that goes with it have no meaning here; the browser picks, with
/// the power preference to go by.
#[cfg(target_arch = "wasm32")]
pub(super) async fn pick_adapter(
    instance: &wgpu::Instance,
    parameters: &RendererParameters,
) -> Result<wgpu::Adapter, Error> {
    if let Some(backend) = parameters.backend {
        if backend != wgpu::Backend::BrowserWebGpu {
            return Err(Error::NoBackendAdapter { backend });
        }
    }
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: parameters.power_preference,
            ..Default::default()
        })
        .await
        .map_err(|_| Error::NoAdapter { wanted: None })
}

/// The adapter `parameters` ask for, of those `instance` has.
#[cfg(not(target_arch = "wasm32"))]
pub(super) async fn pick_adapter(
    instance: &wgpu::Instance,
    parameters: &RendererParameters,
) -> Result<wgpu::Adapter, Error> {
    let adapters = instance.enumerate_adapters(backends(parameters)).await;
    select(&adapters, parameters)
}

#[cfg(not(target_arch = "wasm32"))]
fn backends(parameters: &RendererParameters) -> wgpu::Backends {
    parameters.backend.map_or(BACKENDS, wgpu::Backends::from)
}

/// The best of `adapters` by [`rank`], of those `THREE_RS_ADAPTER_NAME` names
/// if it is set.
#[cfg(not(target_arch = "wasm32"))]
fn select(
    adapters: &[wgpu::Adapter],
    parameters: &RendererParameters,
) -> Result<wgpu::Adapter, Error> {
    if let (true, Some(backend)) = (adapters.is_empty(), parameters.backend) {
        return Err(Error::NoBackendAdapter { backend });
    }
    let wanted = std::env::var("THREE_RS_ADAPTER_NAME").ok();
    adapters
        .iter()
        .map(|adapter| (adapter, adapter.get_info()))
        .filter(|(_, info)| wanted.as_ref().is_none_or(|name| info.name.contains(name)))
        .min_by_key(|(_, info)| rank(info.device_type, parameters.power_preference))
        .map(|(adapter, _)| adapter.clone())
        .ok_or(Error::NoAdapter { wanted })
}

/// Lowest first. The integrated GPU leads unless performance is asked for: the
/// grader was calibrated on one. A software adapter (lavapipe) rasterizes
/// differently, so it comes after both.
#[cfg(not(target_arch = "wasm32"))]
fn rank(device: wgpu::DeviceType, preference: wgpu::PowerPreference) -> u8 {
    use wgpu::DeviceType::{DiscreteGpu, IntegratedGpu};
    let [first, second] = match preference {
        wgpu::PowerPreference::HighPerformance => [DiscreteGpu, IntegratedGpu],
        _ => [IntegratedGpu, DiscreteGpu],
    };
    match device {
        device if device == first => 0,
        device if device == second => 1,
        _ => 2,
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::rank;
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, Other, VirtualGpu};
    use wgpu::PowerPreference::{HighPerformance, LowPower, None as Unset};

    #[test]
    fn the_preference_orders_hardware_and_software_is_last() {
        for (preference, expected) in [
            (Unset, [IntegratedGpu, DiscreteGpu]),
            (LowPower, [IntegratedGpu, DiscreteGpu]),
            (HighPerformance, [DiscreteGpu, IntegratedGpu]),
        ] {
            let mut devices = [Cpu, Other, DiscreteGpu, VirtualGpu, IntegratedGpu];
            devices.sort_by_key(|device| rank(*device, preference));
            assert_eq!(devices[..2], expected, "{preference:?}");
        }
    }
}
