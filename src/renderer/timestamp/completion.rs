use super::{Timestamp, TimestampQuery};
use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::rc::Rc;
use std::sync::{Arc, Mutex, Weak};
use std::task::{Poll, Waker};

#[derive(Clone, Default)]
pub(super) struct Driver(Rc<Requests>);

#[derive(Default)]
struct Requests {
    active: RefCell<[Weak<Completion>; 2]>,
    failed: Cell<bool>,
}

impl Driver {
    pub(super) fn failed(&self) -> bool {
        self.0.failed.get()
    }

    pub(super) fn start(
        &self,
        kind: TimestampQuery,
        state: &Arc<Completion>,
        start: impl FnOnce(),
    ) {
        self.0.active.borrow_mut()[kind as usize] = Arc::downgrade(state);
        #[cfg(not(target_arch = "wasm32"))]
        self.guard(|| {
            start();
            true
        });
        #[cfg(target_arch = "wasm32")]
        start();
    }

    // wgpu 30's native handle_error_fatal unwinds on device loss instead of
    // returning a PollError. Both pools depend on the same device.
    #[cfg(not(target_arch = "wasm32"))]
    fn guard(&self, operation: impl FnOnce() -> bool) {
        if !std::panic::catch_unwind(std::panic::AssertUnwindSafe(operation)).unwrap_or(false) {
            self.0.failed.set(true);
            let active = self.0.active.take();
            for request in active.iter().filter_map(Weak::upgrade) {
                request.finish(None);
            }
        }
    }

    pub(super) fn poll(&self, _device: &wgpu::Device) {
        #[cfg(not(target_arch = "wasm32"))]
        if self
            .0
            .active
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .any(|p| !p.done())
        {
            self.guard(|| _device.poll(wgpu::PollType::Poll).is_ok());
        }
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
        driver: Driver,
        device: wgpu::Device,
    ) -> Option<Timestamp> {
        poll_fn(move |cx| {
            if !self.done() {
                driver.poll(&device);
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
                Self::wake_later(Arc::downgrade(&self));
            }
            Poll::Pending
        })
        .await
    }

    // Native map callbacks require a poll even when the host stops drawing.
    // This timer owns no GPU handles. Only the awaiting task polls the device.
    #[cfg(not(target_arch = "wasm32"))]
    fn wake_later(request: Weak<Self>) {
        // Bound idle executor wakeups to one per millisecond per pending map.
        const RETRY: std::time::Duration = std::time::Duration::from_millis(1);
        std::thread::spawn(move || loop {
            std::thread::sleep(RETRY);
            let Some(request) = request.upgrade() else {
                return;
            };
            let waiters = {
                let mut state = request.0.lock().unwrap();
                if state.waiters.is_empty() {
                    state.timer = false;
                    return;
                }
                std::mem::take(&mut state.waiters)
            };
            for waker in waiters {
                waker.wake();
            }
        });
    }
}
