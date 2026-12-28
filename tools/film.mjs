#!/usr/bin/env node
// Film a three.js example in headless Chrome on a stepped clock, to hold
// beside `viewer <example> --film DIR`: both render frame i at t = i/60 s, so
// the two films compare frame for frame (tools/film_diff.py). The ladder
// grades one still frame per page; this is the check that a page animates as
// three.js's does.
//
// Usage:
//   node tools/film.mjs <example_name> <outDir> [frames]     (default 240)
//   cargo run --release --bin viewer -- <example> --film <outDir2> --frames 240
//   python3 tools/film_diff.py <outDir> <outDir2>
//
// Writes <outDir>/frame_NNNN.png at 800x500, the viewer's default size.
//
// Reads the three.js checkout at $THREE_JS_DIR (default ~/src/vendor/three.js)
// and puppeteer from its node_modules, as tools/dump-webgpu.mjs does. Set
// $CHROME to a Chrome binary if puppeteer's own is not downloaded.
//
// What is stepped: performance.now, Date.now, requestAnimationFrame,
// setTimeout/setInterval of 100 ms or more, and a playing <video>, which is
// paused and sought to where it would be before each frame. Math.random is
// three's e2e seed. What is not: anything the browser runs on its own thread
// (a WebCodecs VideoDecoder, as in webgpu_video_frame), so such a page's film
// is not a reference. A chaotic simulation (webgpu_compute_birds,
// webgpu_volume_fire) starts identical and drifts apart in detail.
import path from 'node:path';
import fs from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const [example, outDir, framesArg] = process.argv.slice(2);
if (!example || !outDir) {
	console.error('usage: node tools/film.mjs <example_name> <outDir> [frames]');
	process.exit(1);
}
const frames = Number(framesArg || 240);
const vendorDir = process.env.THREE_JS_DIR || path.join(process.env.HOME, 'src/vendor/three.js');
const imp = (pkg, rel) => import(pathToFileURL(path.join(vendorDir, 'node_modules', pkg, rel)).href);

const INJECT = String.raw`
(function () {
	if (globalThis._e2eInjected === true) return;
	globalThis._e2eInjected = true;
	Math._random = Math.random;
	let seed = Math.PI / 4;
	Math.random = function () { const x = Math.sin(seed++) * 10000; return x - Math.floor(x); };
	performance._now = performance.now;
	globalThis.__frame = 0;
	const now = () => globalThis.__frame * 1000 / 60;
	Date.now = now;
	Date.prototype.getTime = now;
	performance.now = now;
	if (typeof window === 'undefined') return;
	window.__rafq = [];
	window.requestAnimationFrame = function (cb) { window.__rafq.push(cb); return window.__rafq.length; };
	window.cancelAnimationFrame = function () {};

	// Timers of 100 ms or more run on the stepped clock; shorter ones (loaders,
	// promise shims) stay on real time.
	const realSetTimeout = window.setTimeout.bind(window);
	const realClearTimeout = window.clearTimeout.bind(window);
	const realSetInterval = window.setInterval.bind(window);
	const realClearInterval = window.clearInterval.bind(window);
	window._setTimeout = realSetTimeout;
	const VIRTUAL = 1e9;
	let timers = [];
	let nextTimer = VIRTUAL;
	window.setTimeout = function (fn, delay, ...args) {
		if (!(delay >= 100) || typeof fn !== 'function') return realSetTimeout(fn, delay, ...args);
		timers.push({ id: nextTimer, due: now() + delay, fn, args, every: null });
		return nextTimer++;
	};
	window.setInterval = function (fn, delay, ...args) {
		if (!(delay >= 100) || typeof fn !== 'function') return realSetInterval(fn, delay, ...args);
		timers.push({ id: nextTimer, due: now() + delay, fn, args, every: delay });
		return nextTimer++;
	};
	window.clearTimeout = function (id) {
		if (id >= VIRTUAL) timers = timers.filter((t) => t.id !== id); else realClearTimeout(id);
	};
	window.clearInterval = function (id) {
		if (id >= VIRTUAL) timers = timers.filter((t) => t.id !== id); else realClearInterval(id);
	};

	// A playing <video> follows the stepped clock: it is held at rate 0 and
	// sought to where it would be before each frame.
	const play = HTMLVideoElement.prototype.play;
	const videos = new Map();
	HTMLVideoElement.prototype.play = function () {
		if (!videos.has(this)) {
			const state = { base: null, pageSeek: 0, ours: false };
			videos.set(this, state);
			// Where the page itself last sought to, which is where the film starts.
			this.addEventListener('seeking', () => { if (!state.ours) state.pageSeek = this.currentTime; });
		}
		return play.call(this);
	};
	window.__videosReady = function () {
		for (const v of videos.keys()) if (v.seeking || v.readyState < v.HAVE_CURRENT_DATA) return false;
		return true;
	};
	async function seekVideos() {
		for (const [v, state] of videos) {
			if (state.base === null) { v.pause(); state.base = state.pageSeek; }
			let t = state.base + now() / 1000;
			if (v.loop && v.duration > 0) t %= v.duration; else t = Math.min(t, v.duration);
			state.ours = true;
			await new Promise((resolve) => {
				const done = () => { v.removeEventListener('seeked', done); resolve(); };
				v.addEventListener('seeked', done);
				v.currentTime = t;
				realSetTimeout(done, 2000);
			});
			state.ours = false;
			if ('requestVideoFrameCallback' in v) {
				await new Promise((resolve) => { v.requestVideoFrameCallback(() => resolve()); realSetTimeout(resolve, 250); });
			}
		}
	}

	let started = false;
	window.__step = async function () {
		if (started) globalThis.__frame++;
		started = true;
		await seekVideos();
		const due = timers.filter((t) => t.due <= now()).sort((a, b) => a.due - b.due);
		for (const t of due) {
			if (t.every === null) timers = timers.filter((x) => x.id !== t.id); else t.due += t.every;
			t.fn(...t.args);
		}
		const q = window.__rafq; window.__rafq = [];
		for (const cb of q) cb(now());
	};
	window.TESTING = true;
}());
`;

const { default: puppeteerFull } = await imp('puppeteer', 'lib/puppeteer/puppeteer.js');
const { default: puppeteer } = await imp('puppeteer-core', 'lib/puppeteer/puppeteer-core.js');
await fs.mkdir(outDir, { recursive: true });
const serverMod = await import(pathToFileURL(path.join(vendorDir, 'utils/server.js')).href);
const server = serverMod.createServer({ root: vendorDir });
const port = await new Promise((res, rej) => { server.once('error', rej); server.listen(0, '127.0.0.1', () => res(server.address().port)); });
const cleanPage = await fs.readFile(path.join(vendorDir, 'test/e2e/clean-page.js'), 'utf8');
const builds = {};
for (const name of ['three.core.js', 'three.module.js', 'three.webgpu.js']) {
	builds[name] = (INJECT + '\n' + await fs.readFile(path.join(vendorDir, 'build', name), 'utf8'))
		.replace(/Math\.random\(\) \* 0xffffffff/g, 'Math._random() * 0xffffffff')
		.replace(/this\.trackTimestamp\s*=\s*\(\s*parameters\.trackTimestamp\s*===\s*true\s*\);/,
			"Object.defineProperty(this, 'trackTimestamp', { get: () => false, set: () => {} });");
}
const browser = await puppeteer.launch({
	executablePath: process.env.CHROME || await puppeteerFull.executablePath(),
	headless: 'new',
	args: ['--hide-scrollbars', '--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=vulkan',
		'--ignore-gpu-blocklist', '--disable-gpu-driver-bug-workarounds', '--disable-gpu-watchdog', '--no-sandbox'],
	defaultViewport: { width: 800, height: 500 },
	protocolTimeout: 0,
	userDataDir: path.join(path.dirname(outDir), '.chrome-profile'),
});
let code = 0;
try {
	const page = await browser.newPage();
	await page.setCacheEnabled(false);
	const client = await page.createCDPSession();
	await client.send('Input.setIgnoreInputEvents', { ignore: true });
	await page.evaluateOnNewDocument(INJECT);
	await page.setRequestInterception(true);
	const errors = [];
	page.on('pageerror', (e) => errors.push(String(e.message || e)));
	page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
	page.on('request', async (request) => {
		const url = request.url();
		if (url.endsWith('/favicon.ico')) return request.respond({ status: 204 });
		for (const b in builds) if (url === `http://localhost:${port}/build/${b}`)
			return request.respond({ status: 200, contentType: 'application/javascript; charset=utf-8', body: builds[b] });
		await request.continue();
	});
	await page.goto(`http://localhost:${port}/examples/${example}.html`, { waitUntil: 'networkidle0', timeout: 120000 });
	await page.evaluate(cleanPage);
	await page.waitForNetworkIdle({ timeout: 300000, idleTime: 2000 });
	await page.waitForFunction(() => window.__videosReady(), { polling: 100, timeout: 10000 });
	let empty = 0;
	for (let i = 0; i < frames; i++) {
		// Wait (in real time) for the page to have asked for a frame.
		const ready = await page.evaluate(async () => {
			const start = performance._now();
			while (window.__rafq.length === 0) {
				if (performance._now() - start > 10000) return false;
				await new Promise((r) => window._setTimeout(r, 5));
			}
			await window.__step();
			await new Promise((r) => window._setTimeout(r, 40));
			return true;
		});
		if (!ready) { empty++; console.error(`${example}: no frame requested at ${i}`); break; }
		await fs.writeFile(path.join(outDir, `frame_${String(i).padStart(4, '0')}.png`), await page.screenshot({ type: 'png' }));
	}
	if (errors.length) console.error(`${example}: page errors:\n${[...new Set(errors)].slice(0, 10).join('\n')}`);
	console.log(`${example}: filmed ${frames - empty * 1} frames`);
} catch (e) { console.error(e); code = 1; } finally { await browser.close(); server.close(); }
process.exit(code);
