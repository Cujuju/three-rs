#!/usr/bin/env node
// Browser WebGPU verification for `Texture::from_external_image` (issue #13).
//
// Build the probe first:
//   cargo build --target wasm32-unknown-unknown -p three-rs-web --example external_image_probe
//   wasm-bindgen --target web --out-dir target/web-probe --out-name external_image_probe \
//     target/wasm32-unknown-unknown/debug/examples/external_image_probe.wasm
//
// Usage:
//   node tools/web_canvas_texture.mjs [--dist DIR] [--hardware] [--chrome PATH]

import fs from 'node:fs/promises';
import { existsSync } from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname( fileURLToPath( import.meta.url ) );
const repoRoot = path.resolve( __dirname, '..' );

const SOFTWARE_FLAGS = [
	'--enable-unsafe-webgpu',
	'--enable-features=Vulkan',
	'--use-angle=swiftshader',
	'--use-vulkan=swiftshader',
	'--ignore-gpu-blocklist',
];

const HARDWARE_FLAGS = [
	'--enable-unsafe-webgpu',
	'--enable-features=Vulkan',
	'--use-angle=vulkan',
	'--ignore-gpu-blocklist',
	'--disable-gpu-driver-bug-workarounds',
	'--disable-gpu-watchdog',
];

// Minimal valid 1x1 red PNG (served without CORS headers from a second origin
// to cross-origin-taint a canvas offline).
const ONE_PX_PNG = Buffer.from(
	'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==',
	'base64',
);

function parseArgs( argv ) {

	const options = {
		dist: path.join( repoRoot, 'target/web-probe' ),
		hardware: false,
		chrome: process.env.CHROME || null,
	};
	for ( let i = 0; i < argv.length; i ++ ) {

		const arg = argv[ i ];
		if ( arg === '--dist' ) options.dist = path.resolve( argv[ ++ i ] );
		else if ( arg === '--hardware' ) options.hardware = true;
		else if ( arg === '--chrome' ) options.chrome = argv[ ++ i ];
		else throw new Error( `unrecognised argument: ${arg}` );

	}

	return options;

}

const options = parseArgs( process.argv.slice( 2 ) );
const threeDir = process.env.THREE_JS_DIR || path.join( process.env.HOME, 'src/vendor/three.js' );

async function importFromVendor( pkg, rel ) {

	const file = path.join( threeDir, 'node_modules', pkg, rel );
	return import( pathToFileURL( file ).href );

}

function probeHtml( crossOriginPngUrl ) {

	return `<!DOCTYPE html>
<meta charset="utf-8">
<canvas id="src" width="32" height="32"></canvas>
<script type="module">
  import init, { probe_external_image } from "./external_image_probe.js";

  const CROSS_ORIGIN_PNG = ${JSON.stringify( crossOriginPngUrl )};
  const canvas = document.getElementById("src");

  let copyWarns = 0;
  const origWarn = console.warn.bind(console);
  console.warn = (...args) => {
    if (args.some((a) => String(a).includes("copyExternalImageToTexture failed"))) {
      copyWarns += 1;
    }
    origWarn(...args);
  };

  function paint(mode) {
    if (mode === "resize_zero") {
      canvas.width = 0;
      canvas.height = 0;
      return;
    }
    const [w, h] = mode === "resize_wide" ? [64, 32]
      : (mode === "resize_small" || mode === "resize_recover") ? [16, 16]
      : [32, 32];
    if (canvas.width !== w) canvas.width = w;
    if (canvas.height !== h) canvas.height = h;
    const ctx = canvas.getContext("2d");
    ctx.clearRect(0, 0, w, h);
    if (mode === "quadrants") {
      ctx.fillStyle = "#ff0000"; ctx.fillRect(0, 0, w / 2, h / 2);
      ctx.fillStyle = "#00ff00"; ctx.fillRect(w / 2, 0, w / 2, h / 2);
      ctx.fillStyle = "#0000ff"; ctx.fillRect(0, h / 2, w / 2, h / 2);
      ctx.fillStyle = "#ffff00"; ctx.fillRect(w / 2, h / 2, w / 2, h / 2);
    } else if (mode === "mid_grey") {
      ctx.fillStyle = "rgb(128, 128, 128)"; ctx.fillRect(0, 0, w, h);
    } else if (mode === "half_alpha_red") {
      ctx.fillStyle = "rgba(255, 0, 0, 0.5)"; ctx.fillRect(0, 0, w, h);
    } else if (mode === "solid_red") {
      ctx.fillStyle = "#ff0000"; ctx.fillRect(0, 0, w, h);
    } else if (mode === "solid_green" || mode === "resize_recover") {
      ctx.fillStyle = "#00ff00"; ctx.fillRect(0, 0, w, h);
    } else if (mode === "solid_blue") {
      ctx.fillStyle = "#0000ff"; ctx.fillRect(0, 0, w, h);
    } else if (mode === "resize_wide") {
      ctx.fillStyle = "#00ffff"; ctx.fillRect(0, 0, w / 2, h);
      ctx.fillStyle = "#ff00ff"; ctx.fillRect(w / 2, 0, w / 2, h);
    } else if (mode === "resize_small") {
      ctx.fillStyle = "#ffff00"; ctx.fillRect(0, 0, w, h);
    } else {
      throw new Error("unknown paint mode: " + mode);
    }
  }

  function loadImg(url) {
    return new Promise((resolve, reject) => {
      const img = new Image();
      img.onload = () => resolve(img);
      img.onerror = (e) => reject(new Error("image load failed: " + url));
      img.src = url;
    });
  }

  let goodCanvas = null;
  let recordedBlobUrl = null;
  let playingVideo = null;
  let pendingSeeked = null;

  async function recordTwoColorVideo() {
    if (recordedBlobUrl) return recordedBlobUrl;
    const recCanvas = document.createElement("canvas");
    recCanvas.width = 32;
    recCanvas.height = 32;
    const ctx = recCanvas.getContext("2d");
    const stream = recCanvas.captureStream(30);
    const mime = MediaRecorder.isTypeSupported("video/webm;codecs=vp8")
      ? "video/webm;codecs=vp8"
      : "video/webm";
    const recorder = new MediaRecorder(stream, { mimeType: mime });
    const chunks = [];
    recorder.ondataavailable = (e) => { if (e.data.size > 0) chunks.push(e.data); };
    try {
      recorder.start();
      await Promise.all([waitEvent(recorder, "stop"), paintRecording()]);
    } finally {
      for (const track of stream.getTracks()) track.stop();
    }
    if (!chunks.length) throw new Error("MediaRecorder produced no " + mime + " data");
    const blob = new Blob(chunks, { type: mime });
    recordedBlobUrl = URL.createObjectURL(blob);
    return recordedBlobUrl;

    async function paintRecording() {
      // Two ~450 ms intervals straddle the red and blue seek positions.
      const framesPerColor = 15;
      const frameIntervalMs = 30;
      for (const color of ["#ff0000", "#0000ff"]) {
        ctx.fillStyle = color;
        for (let i = 0; i < framesPerColor; i++) {
          if (recorder.state === "inactive") return;
          ctx.fillRect(0, 0, recCanvas.width, recCanvas.height);
          await new Promise((r) => setTimeout(r, frameIntervalMs));
        }
      }
      recorder.stop();
    }
  }

  function waitEvent(target, name, timeoutMs = 10000) {
    const controller = new AbortController();
    const signal = controller.signal;
    let timer;
    return new Promise((resolve, reject) => {
      timer = setTimeout(() => reject(new Error("timeout waiting for " + name)), timeoutMs);
      target.addEventListener(name, () => resolve(), { signal });
      target.addEventListener("error", (event) => {
        const cause = target.error
          ? "MediaError " + target.error.code + ": " + target.error.message
          : "MediaRecorder: " + (event.error || "recording failed");
        reject(new Error(name + " failed: " + cause));
      }, { signal });
    }).finally(() => {
      clearTimeout(timer);
      controller.abort();
    });
  }

  function harness(cmd) {
    if (cmd.startsWith("paint:")) {
      paint(cmd.slice("paint:".length));
      return null;
    }
    if (cmd === "warn_count") return copyWarns;
    if (cmd === "reset_warns") { copyWarns = 0; return null; }
    if (cmd === "make:no_ctx_canvas") {
      const c = document.createElement("canvas");
      c.width = 32; c.height = 32;
      return c;
    }
    if (cmd === "make:transferred_canvas") {
      const c = document.createElement("canvas");
      c.width = 32; c.height = 32;
      c.transferControlToOffscreen();
      return c;
    }
    if (cmd === "make:good_canvas") {
      goodCanvas = document.createElement("canvas");
      goodCanvas.width = 32; goodCanvas.height = 32;
      const ctx = goodCanvas.getContext("2d");
      ctx.fillStyle = "#00ff00";
      ctx.fillRect(0, 0, 32, 32);
      return goodCanvas;
    }
    if (cmd === "make:offscreen_cyan") {
      const oc = new OffscreenCanvas(32, 32);
      // SwiftShader's Dawn cannot import a GPU-backed OffscreenCanvas mailbox.
      const ctx = oc.getContext("2d", { willReadFrequently: true });
      ctx.fillStyle = "#00ffff";
      ctx.fillRect(0, 0, 32, 32);
      return oc;
    }
    if (cmd === "make:imagedata_blue") {
      const data = new Uint8ClampedArray(32 * 32 * 4);
      for (let i = 0; i < data.length; i += 4) {
        data[i] = 0; data[i + 1] = 0; data[i + 2] = 255; data[i + 3] = 255;
      }
      return new ImageData(data, 32, 32);
    }
    if (cmd === "make:video_frame") {
      return new VideoFrame(canvas, { timestamp: 0 });
    }
    if (cmd === "make:empty_video") {
      return document.createElement("video");
    }
    if (cmd === "video:begin_seek_red") {
      pendingSeeked = waitEvent(playingVideo, "seeked");
      playingVideo.currentTime = 0.05;
      return null;
    }
    throw new Error("unknown harness command: " + cmd);
  }

  async function asyncHarness(cmd) {
    if (cmd === "make:tainted_canvas") {
      const img = await loadImg(CROSS_ORIGIN_PNG);
      const c = document.createElement("canvas");
      c.width = 32; c.height = 32;
      const ctx = c.getContext("2d");
      ctx.drawImage(img, 0, 0, 32, 32);
      return c;
    }
    if (cmd === "taint:good_canvas") {
      const img = await loadImg(CROSS_ORIGIN_PNG);
      // Resize and taint to exercise both failure paths while retaining prior good upload.
      goodCanvas.width = 64; goodCanvas.height = 32;
      const ctx = goodCanvas.getContext("2d");
      ctx.drawImage(img, 0, 0, 64, 32);
      return null;
    }
    if (cmd === "make:bitmap_magenta") {
      const c = document.createElement("canvas");
      c.width = 32; c.height = 32;
      const ctx = c.getContext("2d");
      ctx.fillStyle = "#ff00ff";
      ctx.fillRect(0, 0, 32, 32);
      return await createImageBitmap(c);
    }
    if (cmd === "make:image_yellow") {
      const c = document.createElement("canvas");
      c.width = 32; c.height = 32;
      const ctx = c.getContext("2d");
      ctx.fillStyle = "#ffff00";
      ctx.fillRect(0, 0, 32, 32);
      return await loadImg(c.toDataURL("image/png"));
    }
    if (cmd === "make:metadata_video") {
      const url = await recordTwoColorVideo();
      const v = document.createElement("video");
      v.muted = true;
      v.preload = "metadata";
      const meta = waitEvent(v, "loadedmetadata");
      v.src = url;
      await meta;
      // Ensure readyState is 1 (HAVE_METADATA); some Chromium builds decode frame 0
      // immediately for tiny blob URLs unless we initiate a seek right away.
      if (v.readyState >= 2) {
        v.currentTime = 0.7;
      }
      return v;
    }
    if (cmd === "video:start_playing") {
      const url = await recordTwoColorVideo();
      const v = document.createElement("video");
      v.muted = true;
      v.playsInline = true;
      v.preload = "auto";
      const loaded = waitEvent(v, "loadeddata");
      v.src = url;
      await loaded;
      await v.play();
      // Pause on an early RED frame so playback state is deterministic.
      v.pause();
      if (v.currentTime > 0.25) {
        const s = waitEvent(v, "seeked");
        v.currentTime = 0.05;
        await s;
      }
      playingVideo = v;
      return v;
    }
    if (cmd === "video:seek_blue") {
      const s = waitEvent(playingVideo, "seeked");
      playingVideo.currentTime = 0.7;
      await s;
      return null;
    }
    if (cmd === "video:finish_seek") {
      await pendingSeeked;
      pendingSeeked = null;
      return null;
    }
    throw new Error("unknown async harness command: " + cmd);
  }

  async function checkInvalidRecording() {
    const video = document.createElement("video");
    const url = URL.createObjectURL(new Blob(["invalid WebM"], { type: "video/webm" }));
    try {
      const metadata = waitEvent(video, "loadedmetadata");
      video.src = url;
      await metadata;
      throw new Error("invalid WebM unexpectedly loaded");
    } catch (error) {
      if (!video.error || !error.message.includes("MediaError " + video.error.code)
          || !error.message.includes(video.error.message)) throw error;
    } finally {
      URL.revokeObjectURL(url);
    }
  }

  try {
    await checkInvalidRecording();
    await init();
    const report = await probe_external_image(canvas, harness, asyncHarness);
    window.__probe_result = { ok: true, report };
    document.body.dataset.done = "1";
  } catch (err) {
    window.__probe_result = { ok: false, error: String(err) };
    document.body.dataset.done = "1";
  }
</script>
`;

}

const MIME = {
	'.html': 'text/html; charset=utf-8',
	'.js': 'text/javascript; charset=utf-8',
	'.wasm': 'application/wasm',
};

async function serve( root, html ) {

	const server = http.createServer( async ( req, res ) => {

		const pathname = new URL( req.url, 'http://localhost' ).pathname.replace( /^\/+/, '' );
		if ( pathname === 'favicon.ico' ) {

			res.writeHead( 204 ).end();
			return;

		}

		if ( pathname === 'probe.html' ) {

			res.writeHead( 200, { 'content-type': MIME[ '.html' ] } ).end( html );
			return;

		}

		const file = path.join( root, pathname );
		if ( ! file.startsWith( root ) ) {

			res.writeHead( 403 ).end();
			return;

		}

		try {

			const body = await fs.readFile( file );
			res.writeHead( 200, { 'content-type': MIME[ path.extname( file ) ] || 'application/octet-stream' } );
			res.end( body );

		} catch {

			res.writeHead( 404 ).end();

		}

	} );
	await new Promise( ( resolve ) => server.listen( 0, '127.0.0.1', resolve ) );
	return server;

}

async function serveCrossOriginPng() {

	const server = http.createServer( ( req, res ) => {

		// Intentionally omit Access-Control-Allow-Origin so drawing this image
		// onto a canvas taints it.
		res.writeHead( 200, { 'content-type': 'image/png' } ).end( ONE_PX_PNG );

	} );
	await new Promise( ( resolve ) => server.listen( 0, '127.0.0.1', resolve ) );
	return server;

}

async function main() {

	if ( ! existsSync( path.join( options.dist, 'external_image_probe_bg.wasm' ) ) ) {

		throw new Error(
			`${options.dist} has no external_image_probe build; run cargo build --target wasm32-unknown-unknown -p three-rs-web --example external_image_probe and wasm-bindgen first`,
		);

	}

	const { default: puppeteer } = await importFromVendor( 'puppeteer-core', 'lib/puppeteer/puppeteer-core.js' );
	let executablePath = options.chrome;
	if ( ! executablePath ) {

		const { default: full } = await importFromVendor( 'puppeteer', 'lib/puppeteer/puppeteer.js' );
		executablePath = await full.executablePath();

	}

	const profile = await fs.mkdtemp( path.join( os.tmpdir(), 'three-rs-canvas-probe-' ) );
	const taintServer = await serveCrossOriginPng();
	const crossOriginUrl = `http://127.0.0.1:${taintServer.address().port}/taint.png`;
	const server = await serve( options.dist, probeHtml( crossOriginUrl ) );
	const origin = `http://localhost:${server.address().port}`;
	const flags = [ ...( options.hardware ? HARDWARE_FLAGS : SOFTWARE_FLAGS ), '--no-sandbox', '--hide-scrollbars' ];

	// Windows accelerated VP8 can emit a header-only WebM (#127), independent of WebGPU.
	if ( process.platform === 'win32' ) flags.push( '--disable-accelerated-video-encode' );

	const browser = await puppeteer.launch( {
		executablePath,
		headless: true,
		args: flags,
		userDataDir: profile,
	} );
	try {

		const page = await browser.newPage();
		const errors = [];
		const warns = [];
		let failPageError;
		const pageErrorPromise = new Promise( ( _, reject ) => {

			failPageError = reject;

		} );
		page.on( 'pageerror', ( e ) => {

			const msg = `pageerror: ${e.message || e}`;
			errors.push( msg );
			failPageError( new Error( msg ) );

		} );
		page.on( 'console', ( m ) => {

			if ( m.type() === 'error' ) errors.push( m.text() );
			else warns.push( `[${m.type()}] ${m.text()}` );

		} );

		await page.goto( `${origin}/probe.html`, { waitUntil: 'load' } );
		await Promise.race( [
			page.waitForFunction( () => document.body.dataset.done === '1', { timeout: 60_000 } ),
			pageErrorPromise,
		] );
		const result = await page.evaluate( () => window.__probe_result );
		console.log( `browser: ${await browser.version()}` );
		if ( ! result.ok ) {

			console.error( 'FAIL:', result.error );
			for ( const w of warns ) console.error( '  warn:', w );
			for ( const e of errors ) console.error( '  console:', e );
			process.exit( 1 );

		}

		console.log( result.report );
		if ( errors.length ) {

			console.error( 'FAIL: browser console errors:\n' + errors.join( '\n' ) );
			process.exit( 1 );

		}

	} finally {

		await browser.close();
		server.close();
		taintServer.close();
		await fs.rm( profile, { recursive: true, force: true } );

	}

}

main().catch( ( err ) => {

	console.error( err );
	process.exit( 1 );

} );
