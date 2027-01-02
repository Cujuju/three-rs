//! Two views on one page, sharing one device.
//!
//! Built separately from the deployed shell (`cargo build --target
//! wasm32-unknown-unknown -p three-rs-web --example embedded_views`) and
//! driven by `tools/web_embedded_views.mjs` in headless Chrome.

fn main() {}

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use three_rs::addons::controls::OrbitControls;
    use three_rs::cameras::CameraMut;
    use three_rs::{
        plane_geometry, Color, Mesh, MeshBasicNodeMaterial, ObjectRef, OrthographicCamera,
        Raycaster, Renderer, RendererParameters, Scene, Vector2,
    };
    use three_rs_web::{App, Error, Host, Options, View};
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::HtmlCanvasElement;

    struct Plot {
        renderer: Renderer,
        scene: Scene,
        camera: Rc<RefCell<OrthographicCamera>>,
        controls: OrbitControls,
        frames: Rc<Cell<u32>>,
    }

    impl App for Plot {
        fn renderer(&mut self) -> &mut Renderer {
            &mut self.renderer
        }
        fn with_controls(&mut self, visit: &mut dyn FnMut(&mut OrbitControls, CameraMut<'_>)) {
            visit(
                &mut self.controls,
                CameraMut::Orthographic(&mut self.camera.borrow_mut()),
            );
        }
        fn resize(&mut self, width: f64, height: f64) {
            let mut camera = self.camera.borrow_mut();
            camera.right = width / height;
            camera.left = -camera.right;
            camera.update_projection_matrix();
        }
        fn frame(&mut self, _: f64) -> bool {
            let mut camera = self.camera.borrow_mut();
            let again = self.controls.update(&mut *camera, None);
            self.renderer.render(&self.scene, &mut *camera);
            self.frames.set(self.frames.get() + 1);
            again
        }
    }

    /// Into `reports` if the page gave one, or else the console, where the
    /// driver takes any error for a failure.
    fn report(reports: &Option<js_sys::Array>, error: Error) {
        let message = error.to_string().into();
        match reports {
            Some(reports) => {
                reports.push(&message);
            }
            None => web_sys::console::error_1(&message),
        }
    }

    #[wasm_bindgen]
    pub struct Page {
        host: Host,
        lost: Rc<Cell<bool>>,
    }

    #[wasm_bindgen]
    pub async fn open() -> Result<Page, String> {
        console_error_panic_hook::set_once();
        let lost = Rc::new(Cell::new(false));
        let notify = lost.clone();
        let host = Host::new(move |e| notify.set(matches!(e, Error::DeviceLost(_))))
            .await
            .map_err(|e| e.to_string())?;
        host.device()
            .on_uncaptured_error(std::sync::Arc::new(|error| {
                web_sys::console::error_1(&error.to_string().into());
            }));
        Ok(Page { host, lost })
    }

    #[wasm_bindgen]
    pub struct Panel {
        view: Option<View>,
        frames: Rc<Cell<u32>>,
        camera: Rc<RefCell<OrthographicCamera>>,
        mesh: ObjectRef,
        canvas: HtmlCanvasElement,
    }

    #[wasm_bindgen]
    impl Page {
        pub fn lost(&self) -> bool {
            self.lost.get()
        }

        pub fn mount(
            &self,
            canvas: HtmlCanvasElement,
            continuous: bool,
            ready: js_sys::Promise,
            adaptive: bool,
            reports: Option<js_sys::Array>,
        ) -> Panel {
            let mut parameters = RendererParameters::default();
            parameters.antialias = true;
            let renderer = self.host.renderer(parameters);
            let scene = Scene::new();
            let mut material = MeshBasicNodeMaterial::new();
            material.color = Color::from_hex(if continuous { 0x0000ff } else { 0xff0000 });
            if continuous {
                material.transparent = true;
                material.opacity = 0.5;
            }
            let mesh = Mesh::new(Rc::new(plane_geometry(1.0, 1.0, 1, 1)), Some(material));
            mesh.borrow_mut().rotate_z(std::f64::consts::FRAC_PI_6);
            scene.add(&mesh);
            let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
            camera.object.position.z = 3.0;
            let controls = OrbitControls::new(&mut camera);
            let camera = Rc::new(RefCell::new(camera));
            let frames = Rc::new(Cell::new(0));
            let plot = Plot {
                renderer,
                scene,
                camera: camera.clone(),
                controls,
                frames: frames.clone(),
            };
            let host = self.host.clone();
            let element = canvas.clone();
            let startup_reports = reports.clone();
            let view = View::mount(
                async move {
                    JsFuture::from(ready).await?;
                    let mut options = Options::default();
                    options.continuous = continuous;
                    options.keys = adaptive;
                    if !adaptive {
                        options.pixel_ratio = Some(3.0);
                        options.max_pixel_ratio = Some(2.0);
                    }
                    host.attach(element, plot, true)?
                        .run(options, move |error| {
                            report(&reports, error);
                        })
                },
                move |error| report(&startup_reports, error),
            );
            Panel {
                view: Some(view),
                frames,
                camera,
                mesh,
                canvas,
            }
        }
    }

    #[wasm_bindgen]
    impl Panel {
        pub fn frames(&self) -> u32 {
            self.frames.get()
        }
        pub fn zoom(&self) -> f64 {
            self.camera.borrow().zoom
        }
        pub fn camera_x(&self) -> f64 {
            self.camera.borrow().object.position.x
        }
        pub fn camera_z(&self) -> f64 {
            self.camera.borrow().object.position.z
        }
        pub fn capture(&self) -> Result<String, String> {
            self.view
                .as_ref()
                .unwrap()
                .capture()
                .map_err(|e| e.to_string())
        }
        pub fn pick(&self, x: f64, y: f64) -> bool {
            let rect = self.canvas.get_bounding_client_rect();
            let point = Vector2::new(
                2.0 * (x - rect.left()) / rect.width() - 1.0,
                1.0 - 2.0 * (y - rect.top()) / rect.height(),
            );
            let mut ray = Raycaster::default();
            ray.set_from_camera(&point, &*self.camera.borrow());
            !ray.intersect_object(&self.mesh, false).is_empty()
        }
        pub fn dispose(&mut self) {
            self.view = None;
        }
    }
}
