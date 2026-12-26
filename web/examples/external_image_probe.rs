//! Browser WebGPU verification for `Texture::from_external_image` (issue #13).
//!
//! Built separately from the deployed shell (`cargo build --target
//! wasm32-unknown-unknown -p three-rs-web --example external_image_probe`) and
//! driven by `tools/web_canvas_texture.mjs` in headless Chrome.

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(target_arch = "wasm32")]
mod probe {
    use std::rc::Rc;

    use three_rs::nodes::tsl::{float, texture, texture_level, uv};
    use three_rs::textures::{MinFilter, TextureFilter};
    use three_rs::{
        plane_geometry, Color, ColorSpace, Mesh, MeshBasicNodeMaterial, ObjectRef,
        OrthographicCamera, Renderer, RendererParameters, Scene, Texture,
    };
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    const SIZE: u32 = 32;

    fn camera() -> OrthographicCamera {
        let mut camera = OrthographicCamera::new(-1.0, 1.0, 1.0, -1.0, 0.1, 100.0);
        camera.node.borrow_mut().position.z = 10.0;
        camera.update_matrix_world();
        camera
    }

    fn quad(material: MeshBasicNodeMaterial, x: f64, y: f64, w: f64, h: f64) -> ObjectRef {
        let mesh = Mesh::new(Rc::new(plane_geometry(w, h, 1, 1)), Some(material));
        mesh.borrow_mut().position.set(x, y, 0.0);
        mesh
    }

    fn call_str(cb: &js_sys::Function, arg: &str) -> Result<JsValue, String> {
        cb.call1(&JsValue::NULL, &JsValue::from_str(arg))
            .map_err(|err| format!("js callback({arg}) threw: {err:?}"))
    }

    async fn call_async(cb: &js_sys::Function, arg: &str) -> Result<JsValue, String> {
        let val = call_str(cb, arg)?;
        let promise: js_sys::Promise = val
            .dyn_into()
            .map_err(|_| format!("js async callback({arg}) did not return a Promise"))?;
        JsFuture::from(promise)
            .await
            .map_err(|err| format!("js async callback({arg}) rejected: {err:?}"))
    }

    async fn read_px(renderer: &mut Renderer) -> Result<(u32, u32, Vec<u8>), String> {
        renderer
            .read_canvas_pixels_async()
            .await
            .map_err(|err| format!("read_canvas_pixels_async failed: {err}"))
    }

    fn at(w: u32, pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
        let i = (y as usize * w as usize + x as usize) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    }

    fn same_gpu(a: &Texture, b: &Texture) -> bool {
        a.with_gpu(|ga| b.with_gpu(|gb| ga == gb))
    }

    fn clear_scene(renderer: &mut Renderer, camera: &mut OrthographicCamera) {
        let empty = Scene::new();
        for _ in 0..6 {
            renderer.render(&empty, &mut *camera);
        }
    }

    fn check(cond: bool, msg: impl Into<String>) -> Result<(), String> {
        if cond {
            Ok(())
        } else {
            Err(msg.into())
        }
    }

    fn approx(got: [u8; 3], want: [u8; 3], tol: u8) -> bool {
        got[0].abs_diff(want[0]) <= tol
            && got[1].abs_diff(want[1]) <= tol
            && got[2].abs_diff(want[2]) <= tol
    }

    fn warn_count(cb: &js_sys::Function) -> Result<u32, String> {
        let val = call_str(cb, "warn_count")?;
        Ok(val.as_f64().unwrap_or(0.0) as u32)
    }

    fn reset_warns(cb: &js_sys::Function) -> Result<(), String> {
        let _ = call_str(cb, "reset_warns")?;
        Ok(())
    }

    #[wasm_bindgen]
    pub async fn probe_external_image(
        canvas: web_sys::HtmlCanvasElement,
        harness: js_sys::Function,
        async_harness: js_sys::Function,
    ) -> Result<JsValue, JsValue> {
        console_error_panic_hook::set_once();
        run_probe(canvas, harness, async_harness)
            .await
            .map(|report| JsValue::from_str(&report))
            .map_err(|err| JsValue::from_str(&err))
    }

    async fn run_probe(
        canvas: web_sys::HtmlCanvasElement,
        harness: js_sys::Function,
        async_harness: js_sys::Function,
    ) -> Result<String, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: three_rs::BACKENDS,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let mut renderer = Renderer::with_instance_async(RendererParameters::default(), instance)
            .await
            .map_err(|err| format!("Renderer::with_instance_async failed: {err}"))?;
        renderer.set_pixel_ratio(1.0);
        renderer.set_size(SIZE as f64, SIZE as f64);
        let mut cam = camera();
        let mut summary = Vec::new();

        // 1. Orientation (flip_y true vs false)
        {
            call_str(&harness, "paint:quadrants")?;
            let flipped = Texture::from_external_image(
                wgpu::ExternalImageSource::HTMLCanvasElement(canvas.clone()),
            );
            flipped.set_mag_filter(TextureFilter::Nearest);
            flipped.set_min_filter(MinFilter::Nearest);
            let unflipped = flipped.clone_texture();
            unflipped.set_flip_y(false);

            let scene = Scene::new();
            let mut m1 = MeshBasicNodeMaterial::new();
            m1.color_node = Some(texture(&flipped));
            let mut m2 = MeshBasicNodeMaterial::new();
            m2.color_node = Some(texture(&unflipped));
            scene.add(&quad(m1, -0.5, 0.0, 1.0, 2.0));
            scene.add(&quad(m2, 0.5, 0.0, 1.0, 2.0));

            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let tl = at(w, &px, 4, 8);
            let tr = at(w, &px, 12, 8);
            let bl = at(w, &px, 4, 24);
            let br = at(w, &px, 12, 24);
            check(approx(tl, [255, 0, 0], 4), format!("flip_y=true tl={tl:?}"))?;
            check(approx(tr, [0, 255, 0], 4), format!("flip_y=true tr={tr:?}"))?;
            check(approx(bl, [0, 0, 255], 4), format!("flip_y=true bl={bl:?}"))?;
            check(
                approx(br, [255, 255, 0], 4),
                format!("flip_y=true br={br:?}"),
            )?;
            let utl = at(w, &px, 20, 8);
            let ubl = at(w, &px, 20, 24);
            check(
                approx(utl, [0, 0, 255], 4),
                format!("flip_y=false tl={utl:?}"),
            )?;
            check(
                approx(ubl, [255, 0, 0], 4),
                format!("flip_y=false bl={ubl:?}"),
            )?;
            summary.push(format!(
                "orientation: ok (flip_y=true tl={tl:?} bl={bl:?}; flip_y=false tl={utl:?} bl={ubl:?})"
            ));
        }
        clear_scene(&mut renderer, &mut cam);

        // 2. Colour space (NoColorSpace vs Srgb)
        {
            call_str(&harness, "paint:mid_grey")?;
            let linear = Texture::from_external_image(
                wgpu::ExternalImageSource::HTMLCanvasElement(canvas.clone()),
            );
            let srgb = linear.clone_texture();
            srgb.set_color_space(ColorSpace::Srgb);

            let scene = Scene::new();
            let mut m1 = MeshBasicNodeMaterial::new();
            m1.color_node = Some(texture(&linear));
            let mut m2 = MeshBasicNodeMaterial::new();
            m2.color_node = Some(texture(&srgb));
            scene.add(&quad(m1, -0.5, 0.0, 1.0, 2.0));
            scene.add(&quad(m2, 0.5, 0.0, 1.0, 2.0));

            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let lin_px = at(w, &px, 8, 16);
            let srgb_px = at(w, &px, 24, 16);
            check(
                lin_px[0] > srgb_px[0] + 40,
                format!("sRGB must decode darker than linear: linear={lin_px:?} srgb={srgb_px:?}"),
            )?;
            summary.push(format!(
                "color_space: ok (linear={lin_px:?} srgb={srgb_px:?})"
            ));
        }
        clear_scene(&mut renderer, &mut cam);

        // 3. Alpha & premultiply_alpha
        {
            call_str(&harness, "paint:half_alpha_red")?;
            let straight = Texture::from_external_image(
                wgpu::ExternalImageSource::HTMLCanvasElement(canvas.clone()),
            );
            let premul = straight.clone_texture();
            premul.set_premultiply_alpha(true);

            let scene = Scene::new();
            let mut m1 = MeshBasicNodeMaterial::new();
            m1.color_node = Some(texture(&straight));
            let mut m2 = MeshBasicNodeMaterial::new();
            m2.color_node = Some(texture(&premul));
            scene.add(&quad(m1, -0.5, 0.0, 1.0, 2.0));
            scene.add(&quad(m2, 0.5, 0.0, 1.0, 2.0));

            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let st_px = at(w, &px, 8, 16);
            let pm_px = at(w, &px, 24, 16);
            check(
                st_px[0] > 235,
                format!("straight alpha RGB expected ~255, got {st_px:?}"),
            )?;
            // Linear 0.5 (~128/255 in Rgba8Unorm) encodes to sRGB ~188 on the canvas.
            check(
                (175..=200).contains(&pm_px[0]),
                format!("premultiplied alpha RGB expected ~188, got {pm_px:?}"),
            )?;

            let mut blend_scene = Scene::new();
            blend_scene.set_background(Color::from_hex(0x0000ff));
            let mut m_blend = MeshBasicNodeMaterial::new();
            m_blend.map = Some(straight);
            m_blend.transparent = true;
            blend_scene.add(&quad(m_blend, 0.0, 0.0, 2.0, 2.0));
            renderer.render(&blend_scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let bl_px = at(w, &px, 16, 16);
            check(
                bl_px[0] > 80 && bl_px[2] > 80,
                format!("alpha blend over blue must have both R and B, got {bl_px:?}"),
            )?;
            summary.push(format!(
                "alpha: ok (straight={st_px:?} premul={pm_px:?} blend_over_blue={bl_px:?})"
            ));
        }
        clear_scene(&mut renderer, &mut cam);

        // 4. Mipmaps & empty set_mipmaps(vec![]) safety
        {
            call_str(&harness, "paint:quadrants")?;
            let with_mips = Texture::from_external_image(
                wgpu::ExternalImageSource::HTMLCanvasElement(canvas.clone()),
            );
            let no_mips = with_mips.clone_texture();
            no_mips.set_generate_mipmaps(false);

            let scene = Scene::new();
            let mut m1 = MeshBasicNodeMaterial::new();
            m1.color_node = Some(texture_level(&with_mips, uv(), float(5.0)));
            let mut m2 = MeshBasicNodeMaterial::new();
            m2.color_node = Some(texture(&no_mips));
            scene.add(&quad(m1, -0.5, 0.0, 1.0, 2.0));
            scene.add(&quad(m2, 0.5, 0.0, 1.0, 2.0));

            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let mip_px = at(w, &px, 8, 16);
            check(
                with_mips.with_gpu(|g| g.mip_level_count()) == 6,
                "expected 6 mip levels for 32x32",
            )?;
            check(
                no_mips.with_gpu(|g| g.mip_level_count()) == 1,
                "expected 1 mip level when disabled",
            )?;
            check(
                mip_px[0] > 100 && mip_px[1] > 100 && (40..=160).contains(&mip_px[2]),
                format!("mip 5 average of RGBY quadrants unexpected: {mip_px:?}"),
            )?;

            // Clearing empty mipmaps must not wipe out the browser source.
            call_str(&harness, "paint:solid_green")?;
            with_mips.set_mipmaps(Vec::new());
            with_mips.set_needs_update();
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let after_empty_mips = at(w, &px, 8, 16);
            check(
                approx(after_empty_mips, [0, 255, 0], 4),
                format!("set_mipmaps(vec![]) must keep canvas source, got {after_empty_mips:?}"),
            )?;
            summary.push(format!(
                "mipmaps: ok (levels=6 mip5={mip_px:?} after_empty_mipmaps={after_empty_mips:?})"
            ));
        }
        clear_scene(&mut renderer, &mut cam);

        // 5. Clones don't share uploads; cloning after repaint sees new pixels;
        //    set_external_image on a shared CPU texture splits cleanly.
        {
            call_str(&harness, "paint:solid_red")?;
            let a = Texture::from_external_image(wgpu::ExternalImageSource::HTMLCanvasElement(
                canvas.clone(),
            ));

            let scene = Scene::new();
            let mut m1 = MeshBasicNodeMaterial::new();
            m1.color_node = Some(texture(&a));
            scene.add(&quad(m1, -0.5, 0.0, 1.0, 2.0));

            renderer.render(&scene, &mut cam);
            let a_gpu = a.with_gpu(|g| g.clone());

            // Repaint GREEN without marking `a`, then clone `b`: `b` must upload GREEN,
            // while `a` stays RED without uploading again.
            call_str(&harness, "paint:solid_green")?;
            let b = a.clone_texture();
            let mut m2 = MeshBasicNodeMaterial::new();
            m2.color_node = Some(texture(&b));
            scene.add(&quad(m2, 0.5, 0.0, 1.0, 2.0));

            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            check(
                !same_gpu(&a, &b),
                "browser-source clones must not share GPU uploads",
            )?;
            let a_f2 = at(w, &px, 8, 16);
            let b_f2 = at(w, &px, 24, 16);
            check(
                approx(a_f2, [255, 0, 0], 4),
                format!("a unmarked must stay RED, got {a_f2:?}"),
            )?;
            check(
                approx(b_f2, [0, 255, 0], 4),
                format!("clone after repaint must see GREEN, got {b_f2:?}"),
            )?;

            // Repaint BLUE and mark only `a`: `a` rewrites in place, `b` stays GREEN.
            call_str(&harness, "paint:solid_blue")?;
            a.set_needs_update();
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            check(
                a.with_gpu(|g| g == &a_gpu),
                "a must rewrite its own GPU texture in place",
            )?;
            let a_f3 = at(w, &px, 8, 16);
            let b_f3 = at(w, &px, 24, 16);
            check(
                approx(a_f3, [0, 0, 255], 4),
                format!("a frame 3 expected BLUE, got {a_f3:?}"),
            )?;
            check(
                approx(b_f3, [0, 255, 0], 4),
                format!("b unmarked must stay GREEN, got {b_f3:?}"),
            )?;

            // Shared CPU texture switched to external image via set_external_image
            // must mint a new content id so its CPU sibling stays untouched.
            let cpu_a = Texture::new(32, 32, Some([255u8, 0, 0, 255].repeat(32 * 32)));
            let cpu_b = cpu_a.clone_texture();
            let switch_scene = Scene::new();
            let mut sm1 = MeshBasicNodeMaterial::new();
            sm1.color_node = Some(texture(&cpu_a));
            let mut sm2 = MeshBasicNodeMaterial::new();
            sm2.color_node = Some(texture(&cpu_b));
            switch_scene.add(&quad(sm1, -0.5, 0.0, 1.0, 2.0));
            switch_scene.add(&quad(sm2, 0.5, 0.0, 1.0, 2.0));
            renderer.render(&switch_scene, &mut cam);
            check(
                same_gpu(&cpu_a, &cpu_b),
                "CPU clones must start on shared GPU upload",
            )?;

            call_str(&harness, "paint:solid_green")?;
            cpu_a.set_external_image(wgpu::ExternalImageSource::HTMLCanvasElement(canvas.clone()));
            renderer.render(&switch_scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            check(
                !same_gpu(&cpu_a, &cpu_b),
                "set_external_image must split from shared CPU sibling",
            )?;
            let sw_a = at(w, &px, 8, 16);
            let sw_b = at(w, &px, 24, 16);
            check(
                approx(sw_a, [0, 255, 0], 4),
                format!("switched cpu_a expected GREEN, got {sw_a:?}"),
            )?;
            check(
                approx(sw_b, [255, 0, 0], 4),
                format!("unmarked cpu_b must stay RED, got {sw_b:?}"),
            )?;
            summary.push(format!(
                "clones_and_switch: ok (clone_after_repaint a={a_f2:?} b={b_f2:?}; f3 a={a_f3:?} b={b_f3:?}; cpu_switch a={sw_a:?} b={sw_b:?})"
            ));
        }
        clear_scene(&mut renderer, &mut cam);

        // 6. Canvas resize (grow, shrink, 0x0 keeps last good frame, recover)
        {
            call_str(&harness, "paint:solid_red")?;
            let tex = Texture::from_external_image(wgpu::ExternalImageSource::HTMLCanvasElement(
                canvas.clone(),
            ));
            tex.set_mag_filter(TextureFilter::Nearest);
            tex.set_min_filter(MinFilter::Nearest);

            let scene = Scene::new();
            let mut mat = MeshBasicNodeMaterial::new();
            mat.color_node = Some(texture(&tex));
            scene.add(&quad(mat, 0.0, 0.0, 2.0, 2.0));

            renderer.render(&scene, &mut cam);
            check(
                tex.with_gpu(|g| (g.width(), g.height())) == (32, 32),
                "initial 32x32",
            )?;

            call_str(&harness, "paint:resize_wide")?;
            tex.set_needs_update();
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            check(
                tex.size() == (64, 32) && tex.with_gpu(|g| (g.width(), g.height())) == (64, 32),
                "gpu must resize to 64x32",
            )?;
            let left = at(w, &px, 8, 16);
            let right = at(w, &px, 24, 16);
            check(
                approx(left, [0, 255, 255], 4),
                format!("wide left expected CYAN, got {left:?}"),
            )?;
            check(
                approx(right, [255, 0, 255], 4),
                format!("wide right expected MAGENTA, got {right:?}"),
            )?;

            call_str(&harness, "paint:resize_small")?;
            tex.set_needs_update();
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            check(
                tex.with_gpu(|g| (g.width(), g.height())) == (16, 16),
                "gpu must shrink to 16x16",
            )?;
            let small = at(w, &px, 16, 16);
            check(
                approx(small, [255, 255, 0], 4),
                format!("shrunk expected YELLOW, got {small:?}"),
            )?;

            // Resizing an already-uploaded canvas to 0x0 keeps the previous good frame.
            call_str(&harness, "paint:resize_zero")?;
            tex.set_needs_update();
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let zero_kept = at(w, &px, 16, 16);
            check(
                approx(zero_kept, [255, 255, 0], 4),
                format!("0x0 after good upload must keep YELLOW, got {zero_kept:?}"),
            )?;

            call_str(&harness, "paint:resize_recover")?;
            tex.set_needs_update();
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let rec = at(w, &px, 16, 16);
            check(
                approx(rec, [0, 255, 0], 4),
                format!("recovered expected GREEN, got {rec:?}"),
            )?;

            // Switching to a video that is still loading keeps the frame and its size,
            // even when another size was set in between and never rendered.
            let loading: web_sys::HtmlVideoElement = call_str(&harness, "make:empty_video")?
                .dyn_into()
                .map_err(|_| "empty_video is not HtmlVideoElement")?;
            call_str(&harness, "paint:resize_wide")?;
            tex.set_external_image(wgpu::ExternalImageSource::HTMLCanvasElement(canvas.clone()));
            tex.set_external_image(wgpu::ExternalImageSource::HTMLVideoElement(loading.clone()));
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let swap_kept = at(w, &px, 16, 16);
            check(
                approx(swap_kept, [0, 255, 0], 4),
                format!("unready source must keep GREEN, got {swap_kept:?}"),
            )?;
            check(
                tex.size() == (16, 16),
                format!("kept frame is 16x16, got {:?}", tex.size()),
            )?;
            tex.set_external_image(wgpu::ExternalImageSource::HTMLVideoElement(loading));
            check(
                tex.size() == (16, 16),
                format!(
                    "size before rendering must stay 16x16, got {:?}",
                    tex.size()
                ),
            )?;
            summary.push(format!(
                "canvas_resize: ok (64x32 left={left:?} right={right:?}; 16x16={small:?}; 0x0_kept={zero_kept:?}; recover={rec:?}; unready_swap_kept={swap_kept:?})"
            ));
        }
        clear_scene(&mut renderer, &mut cam);

        // 7. Unusable canvases (no-context, cross-origin tainted, offscreen-transferred):
        //    no panic, black on first bind, keeps last frame on later failure, warns once per version.
        {
            reset_warns(&harness)?;
            let no_ctx: web_sys::HtmlCanvasElement = call_str(&harness, "make:no_ctx_canvas")?
                .dyn_into()
                .map_err(|_| "no_ctx_canvas is not HtmlCanvasElement")?;
            let tainted: web_sys::HtmlCanvasElement =
                call_async(&async_harness, "make:tainted_canvas")
                    .await?
                    .dyn_into()
                    .map_err(|_| "tainted_canvas is not HtmlCanvasElement")?;
            let transferred: web_sys::HtmlCanvasElement =
                call_str(&harness, "make:transferred_canvas")?
                    .dyn_into()
                    .map_err(|_| "transferred_canvas is not HtmlCanvasElement")?;

            let t_no_ctx =
                Texture::from_external_image(wgpu::ExternalImageSource::HTMLCanvasElement(no_ctx));
            let t_tainted =
                Texture::from_external_image(wgpu::ExternalImageSource::HTMLCanvasElement(tainted));
            let t_trans = Texture::from_external_image(
                wgpu::ExternalImageSource::HTMLCanvasElement(transferred),
            );

            let scene = Scene::new();
            for (tex, x) in [(&t_no_ctx, -0.66), (&t_tainted, 0.0), (&t_trans, 0.66)] {
                let mut mat = MeshBasicNodeMaterial::new();
                mat.color_node = Some(texture(tex));
                scene.add(&quad(mat, x, 0.0, 0.66, 2.0));
            }
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p1 = at(w, &px, 5, 16);
            let p2 = at(w, &px, 16, 16);
            let p3 = at(w, &px, 27, 16);
            check(approx(p1, [0, 0, 0], 2), format!("no-ctx canvas={p1:?}"))?;
            check(approx(p2, [0, 0, 0], 2), format!("tainted canvas={p2:?}"))?;
            check(
                approx(p3, [0, 0, 0], 2),
                format!("transferred canvas={p3:?}"),
            )?;
            let warns_f1 = warn_count(&harness)?;
            check(
                warns_f1 >= 1,
                format!("expected copy-failure warnings on unusable canvases, got {warns_f1}"),
            )?;

            // Second frame without set_needs_update must NOT log again.
            renderer.render(&scene, &mut cam);
            let warns_f2 = warn_count(&harness)?;
            check(
                warns_f2 == warns_f1,
                format!("must log once per version: f1={warns_f1} f2={warns_f2}"),
            )?;

            // Good upload that later becomes tainted (even at a new size) keeps last good pixels.
            let good_then_bad: web_sys::HtmlCanvasElement = call_str(&harness, "make:good_canvas")?
                .dyn_into()
                .map_err(|_| "good_canvas is not HtmlCanvasElement")?;
            let t_keep = Texture::from_external_image(
                wgpu::ExternalImageSource::HTMLCanvasElement(good_then_bad),
            );
            let keep_scene = Scene::new();
            let mut km = MeshBasicNodeMaterial::new();
            km.color_node = Some(texture(&t_keep));
            keep_scene.add(&quad(km, 0.0, 0.0, 2.0, 2.0));
            renderer.render(&keep_scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            check(
                approx(at(w, &px, 16, 16), [0, 255, 0], 4),
                "good_canvas starts GREEN",
            )?;

            let _ = call_async(&async_harness, "taint:good_canvas").await?;
            t_keep.set_needs_update();
            renderer.render(&keep_scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let kept_after_taint = at(w, &px, 16, 16);
            check(
                approx(kept_after_taint, [0, 255, 0], 4),
                format!("tainted copy after good upload must keep GREEN, got {kept_after_taint:?}"),
            )?;
            summary.push(format!(
                "unusable_canvases: ok (no_ctx={p1:?} tainted={p2:?} transferred={p3:?} warns={warns_f1}->{warns_f2}; kept_after_taint={kept_after_taint:?})"
            ));
        }
        clear_scene(&mut renderer, &mut cam);

        // 8. Every other ExternalImageSource variant: OffscreenCanvas, ImageBitmap,
        //    HTMLImageElement, ImageData, VideoFrame.
        {
            reset_warns(&harness)?;
            let offscreen: web_sys::OffscreenCanvas = call_str(&harness, "make:offscreen_cyan")?
                .dyn_into()
                .map_err(|_| "offscreen_cyan is not OffscreenCanvas")?;
            let bitmap: web_sys::ImageBitmap = call_async(&async_harness, "make:bitmap_magenta")
                .await?
                .dyn_into()
                .map_err(|_| "bitmap_magenta is not ImageBitmap")?;
            let img_elem: web_sys::HtmlImageElement =
                call_async(&async_harness, "make:image_yellow")
                    .await?
                    .dyn_into()
                    .map_err(|_| "image_yellow is not HtmlImageElement")?;
            let img_data: web_sys::ImageData = call_str(&harness, "make:imagedata_blue")?
                .dyn_into()
                .map_err(|_| "imagedata_blue is not ImageData")?;

            let t_off =
                Texture::from_external_image(wgpu::ExternalImageSource::OffscreenCanvas(offscreen));
            let t_bmp = Texture::from_external_image(wgpu::ExternalImageSource::ImageBitmap(
                bitmap.clone(),
            ));
            let t_img =
                Texture::from_external_image(wgpu::ExternalImageSource::HTMLImageElement(img_elem));
            let t_dat =
                Texture::from_external_image(wgpu::ExternalImageSource::ImageData(img_data));

            let scene = Scene::new();
            for (tex, (x, y)) in [
                (&t_off, (-0.5, 0.5)),
                (&t_bmp, (0.5, 0.5)),
                (&t_img, (-0.5, -0.5)),
                (&t_dat, (0.5, -0.5)),
            ] {
                let mut mat = MeshBasicNodeMaterial::new();
                mat.color_node = Some(texture(tex));
                scene.add(&quad(mat, x, y, 1.0, 1.0));
            }
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p_off = at(w, &px, 8, 8);
            let p_bmp = at(w, &px, 24, 8);
            let p_img = at(w, &px, 8, 24);
            let p_dat = at(w, &px, 24, 24);
            check(
                approx(p_off, [0, 255, 255], 4),
                format!("OffscreenCanvas={p_off:?}"),
            )?;
            check(
                approx(p_bmp, [255, 0, 255], 4),
                format!("ImageBitmap={p_bmp:?}"),
            )?;
            check(
                approx(p_img, [255, 255, 0], 4),
                format!("HTMLImageElement={p_img:?}"),
            )?;
            check(
                approx(p_dat, [0, 0, 255], 4),
                format!("ImageData={p_dat:?}"),
            )?;

            // Closing ImageBitmap keeps previous upload without panic or warning.
            bitmap.close();
            t_bmp.set_needs_update();
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p_bmp_closed = at(w, &px, 24, 8);
            check(
                approx(p_bmp_closed, [255, 0, 255], 4),
                format!("closed ImageBitmap must keep MAGENTA, got {p_bmp_closed:?}"),
            )?;

            // Live VideoFrame -> GREEN; closed VideoFrame after good upload keeps GREEN;
            // closed VideoFrame on first bind renders black.
            call_str(&harness, "paint:solid_green")?;
            let vf: web_sys::VideoFrame = call_str(&harness, "make:video_frame")?
                .dyn_into()
                .map_err(|_| "video_frame is not VideoFrame")?;
            let t_vf = Texture::from_external_image(wgpu::ExternalImageSource::VideoFrame(
                Clone::clone(&vf),
            ));
            check(
                !t_vf.borrow().generate_mipmaps,
                "VideoFrame default generate_mipmaps=false",
            )?;
            check(
                t_vf.borrow().min_filter == MinFilter::Linear,
                "VideoFrame default min_filter=Linear",
            )?;

            let vf_scene = Scene::new();
            let mut vfm = MeshBasicNodeMaterial::new();
            vfm.color_node = Some(texture(&t_vf));
            vf_scene.add(&quad(vfm, 0.0, 0.0, 2.0, 2.0));
            renderer.render(&vf_scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p_vf_live = at(w, &px, 16, 16);
            check(
                approx(p_vf_live, [0, 255, 0], 4),
                format!("live VideoFrame={p_vf_live:?}"),
            )?;

            vf.close();
            t_vf.set_needs_update();
            renderer.render(&vf_scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p_vf_closed_kept = at(w, &px, 16, 16);
            check(
                approx(p_vf_closed_kept, [0, 255, 0], 4),
                format!("closed VideoFrame after upload must keep GREEN, got {p_vf_closed_kept:?}"),
            )?;

            let t_vf_dead = Texture::from_external_image(wgpu::ExternalImageSource::VideoFrame(vf));
            let dead_scene = Scene::new();
            let mut dm = MeshBasicNodeMaterial::new();
            dm.color_node = Some(texture(&t_vf_dead));
            dead_scene.add(&quad(dm, 0.0, 0.0, 2.0, 2.0));
            renderer.render(&dead_scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p_vf_dead = at(w, &px, 16, 16);
            check(
                approx(p_vf_dead, [0, 0, 0], 2),
                format!("closed VideoFrame on first bind must be black, got {p_vf_dead:?}"),
            )?;
            summary.push(format!(
                "all_source_types: ok (offscreen={p_off:?} bitmap={p_bmp:?} img={p_img:?} imagedata={p_dat:?} vf_live={p_vf_live:?} vf_closed_kept={p_vf_closed_kept:?} vf_dead={p_vf_dead:?})"
            ));
        }
        clear_scene(&mut renderer, &mut cam);

        // 9. HTMLVideoElement: unloaded (readyState=0), metadata-only (readyState=1 with
        //    non-zero size -> 0 warnings), playing (frame 1 -> frame 2), seeking (retains
        //    previous frame!), and post-seek frame.
        {
            reset_warns(&harness)?;
            let empty_video: web_sys::HtmlVideoElement = call_str(&harness, "make:empty_video")?
                .dyn_into()
                .map_err(|_| "empty_video is not HtmlVideoElement")?;
            let meta_video: web_sys::HtmlVideoElement =
                call_async(&async_harness, "make:metadata_video")
                    .await?
                    .dyn_into()
                    .map_err(|_| "metadata_video is not HtmlVideoElement")?;
            check(
                meta_video.ready_state() == 1
                    && meta_video.video_width() > 0
                    && meta_video.video_height() > 0,
                format!(
                    "metadata_video expected readyState=1 with non-zero size, got rs={} {}x{}",
                    meta_video.ready_state(),
                    meta_video.video_width(),
                    meta_video.video_height()
                ),
            )?;

            let t_empty = Texture::from_external_image(
                wgpu::ExternalImageSource::HTMLVideoElement(empty_video),
            );
            let t_meta = Texture::from_external_image(wgpu::ExternalImageSource::HTMLVideoElement(
                meta_video,
            ));
            check(
                !t_empty.borrow().generate_mipmaps,
                "video default generate_mipmaps=false",
            )?;
            check(
                t_empty.borrow().min_filter == MinFilter::Linear,
                "video default min_filter=Linear",
            )?;

            let scene = Scene::new();
            let mut m1 = MeshBasicNodeMaterial::new();
            m1.color_node = Some(texture(&t_empty));
            let mut m2 = MeshBasicNodeMaterial::new();
            m2.color_node = Some(texture(&t_meta));
            scene.add(&quad(m1, -0.5, 0.0, 1.0, 2.0));
            scene.add(&quad(m2, 0.5, 0.0, 1.0, 2.0));
            renderer.render(&scene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            check(
                approx(at(w, &px, 8, 16), [0, 0, 0], 2),
                "empty video must be black",
            )?;
            check(
                approx(at(w, &px, 24, 16), [0, 0, 0], 2),
                "metadata-only video must be black",
            )?;
            // Proves `readyState < HAVE_CURRENT_DATA` skipped copyExternalImageToTexture
            // even though videoWidth/videoHeight > 0.
            check(
                warn_count(&harness)? == 0,
                format!(
                    "metadata-only video must not call copyExternalImageToTexture (warns={})",
                    warn_count(&harness)?
                ),
            )?;

            // Recorded playing video: starts RED, advances to BLUE, seeks back to RED.
            let playing_video: web_sys::HtmlVideoElement =
                call_async(&async_harness, "video:start_playing")
                    .await?
                    .dyn_into()
                    .map_err(|_| "playing_video is not HtmlVideoElement")?;
            let t_vid = Texture::from_external_image(wgpu::ExternalImageSource::HTMLVideoElement(
                playing_video.clone(),
            ));
            let vscene = Scene::new();
            let mut vm = MeshBasicNodeMaterial::new();
            vm.color_node = Some(texture(&t_vid));
            vscene.add(&quad(vm, 0.0, 0.0, 2.0, 2.0));

            renderer.render(&vscene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p_play1 = at(w, &px, 16, 16);
            check(
                p_play1[0] > 170 && p_play1[2] < 80,
                format!("playing video frame 1 expected RED-ish, got {p_play1:?}"),
            )?;

            // Advance to second half of clip (BLUE).
            let _ = call_async(&async_harness, "video:seek_blue").await?;
            t_vid.set_needs_update();
            renderer.render(&vscene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p_play2 = at(w, &px, 16, 16);
            check(
                p_play2[2] > 170 && p_play2[0] < 80,
                format!("playing video frame 2 expected BLUE-ish, got {p_play2:?}"),
            )?;

            // Start a seek back to 0 (readyState drops to 1 while seeking):
            // updating during the seek must keep BLUE, NOT flash black.
            let _ = call_str(&harness, "video:begin_seek_red")?;
            check(
                playing_video.ready_state() < web_sys::HtmlMediaElement::HAVE_CURRENT_DATA,
                format!(
                    "expected readyState < HAVE_CURRENT_DATA mid-seek, got {}",
                    playing_video.ready_state()
                ),
            )?;
            t_vid.set_needs_update();
            renderer.render(&vscene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p_mid_seek = at(w, &px, 16, 16);
            check(
                p_mid_seek[2] > 170 && p_mid_seek[0] < 80,
                format!("mid-seek video must retain BLUE frame, got {p_mid_seek:?}"),
            )?;

            // Wait for seeked -> frame 1 RED returns!
            let _ = call_async(&async_harness, "video:finish_seek").await?;
            t_vid.set_needs_update();
            renderer.render(&vscene, &mut cam);
            let (w, _, px) = read_px(&mut renderer).await?;
            let p_after_seek = at(w, &px, 16, 16);
            check(
                p_after_seek[0] > 170 && p_after_seek[2] < 80,
                format!("post-seek video expected RED-ish, got {p_after_seek:?}"),
            )?;
            check(
                warn_count(&harness)? == 0,
                format!(
                    "video playback/seek must produce 0 warnings, got {}",
                    warn_count(&harness)?
                ),
            )?;

            summary.push(format!(
                "video_playback_and_seek: ok (frame1={p_play1:?} frame2={p_play2:?} mid_seek={p_mid_seek:?} after_seek={p_after_seek:?})"
            ));
        }

        Ok(summary.join("\n"))
    }
}
