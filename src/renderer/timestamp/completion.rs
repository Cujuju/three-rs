use super::{Timestamp, TimestampQuery};
use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::rc::Rc;
use std::sync::{Arc, Mutex, Weak};
use std::task::{Poll, Waker};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    cell::OnceCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

#[derive(Clone, Default)]
pub(super) struct Driver(Rc<Requests>);

#[derive(Default)]
struct Requests {
    active: RefCell<[Weak<Completion>; 2]>,
    failed: Cell<bool>,
    #[cfg(not(target_arch = "wasm32"))]
    probe: OnceCell<wgpu::Buffer>,
    #[cfg(not(target_arch = "wasm32"))]
    timer: OnceCell<mpsc::Sender<Weak<Completion>>>,
}

impl Driver {
    pub(super) fn failed(&self) -> bool {
        self.0.failed.get()
    }

    // Allocate alongside the first query pool. The device can already be
    // lost by the time the host first requests a resolve.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn prepare(&self, device: &wgpu::Device) {
        self.0.probe.get_or_init(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("three-rs timestamp device probe"),
                size: wgpu::MAP_ALIGNMENT,
                usage: wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
    }

    pub(super) fn start(&self, kind: TimestampQuery, state: &Arc<Completion>) -> bool {
        self.0.active.borrow_mut()[kind as usize] = Arc::downgrade(state);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.check_device()
        }
        #[cfg(target_arch = "wasm32")]
        {
            true
        }
    }

    // A map on an already lost device fails synchronously. Cancel a
    // successful request before the probe can be reused.
    #[cfg(not(target_arch = "wasm32"))]
    fn check_device(&self) -> bool {
        let probe = self.0.probe.get().expect("started readback has a probe");
        let failed = Arc::new(AtomicBool::new(false));
        let signal = failed.clone();
        probe
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                signal.store(result.is_err(), Ordering::Release);
            });
        if failed.load(Ordering::Acquire) {
            self.0.failed.set(true);
            let active = self.0.active.take();
            for request in active.iter().filter_map(Weak::upgrade) {
                request.finish(None);
            }
            return false;
        }
        probe.unmap();
        true
    }

    // One sleeping timer per active driver. It only holds weak requests.
    // Dropping the last driver disconnects the channel and ends the timer.
    #[cfg(not(target_arch = "wasm32"))]
    fn wake_later(&self, request: Weak<Completion>) {
        let timer = self.0.timer.get_or_init(|| {
            let (send, receive) = mpsc::channel::<Weak<Completion>>();
            std::thread::spawn(move || {
                // Limit idle-executor polls to one per millisecond per map.
                const RETRY: std::time::Duration = std::time::Duration::from_millis(1);
                while let Ok(first) = receive.recv() {
                    std::thread::sleep(RETRY);
                    let mut batch = vec![first];
                    batch.extend(receive.try_iter());
                    for request in batch.into_iter().filter_map(|weak| weak.upgrade()) {
                        let waiters = {
                            let mut state = request.0.lock().unwrap();
                            state.timer = false;
                            std::mem::take(&mut state.waiters)
                        };
                        for waker in waiters {
                            waker.wake();
                        }
                    }
                }
            });
            send
        });
        timer.send(request).expect("timestamp timer is alive");
    }
}

#[derive(Default)]
pub(super) struct Completion(Mutex<State>);

#[derive(Default)]
struct State {
    result: Option<Option<Timestamp>>,
    waiters: Vec<Waker>,
    #[cfg(not(target_arch = "wasm32"))]
    timer: bool,
}

impl Completion {
    pub(super) fn done(&self) -> bool {
        self.0.lock().unwrap().result.is_some()
    }

    pub(super) fn finish(&self, result: Option<Timestamp>) {
        let waiters = {
            let mut state = self.0.lock().unwrap();
            if state.result.is_some() {
                return;
            }
            state.result = Some(result);
            std::mem::take(&mut state.waiters)
        };
        for waker in waiters {
            waker.wake();
        }
    }

    pub(super) async fn wait(
        self: Arc<Self>,
        _driver: Driver,
        _queue: wgpu::Queue,
    ) -> Option<Timestamp> {
        poll_fn(move |cx| {
            #[cfg(not(target_arch = "wasm32"))]
            // Native submission drives callbacks without Device::poll's fatal loss path.
            if !self.done() && _driver.check_device() {
                _queue.submit([]);
            }
            let mut state = self.0.lock().unwrap();
            if let Some(result) = &state.result {
                return Poll::Ready(result.clone());
            }
            if !state.waiters.iter().any(|w| w.will_wake(cx.waker())) {
                state.waiters.push(cx.waker().clone());
            }
            #[cfg(not(target_arch = "wasm32"))]
            if !state.timer {
                state.timer = true;
                _driver.wake_later(Arc::downgrade(&self));
            }
            Poll::Pending
        })
        .await
    }
}
