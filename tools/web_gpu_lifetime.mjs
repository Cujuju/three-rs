// Run from the workspace root with THREE_JS_DIR and optionally CHROME set.
// Build a browser-only probe, then instrument Dawn's JS entry points in Chromium.
import { execFileSync } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { once } from 'node:events';

const vendor = createRequire(resolve(process.env.THREE_JS_DIR, 'package.json'));
const puppeteer = vendor('puppeteer');
const out = resolve('target/web-gpu-lifetime');
const messages = execFileSync('cargo', [
    '+1.100.1', 'build', '-p', 'three-rs-web', '--test', 'gpu_lifetime',
    '--target', 'wasm32-unknown-unknown', '--message-format=json'
], { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
const wasm = messages.trim().split('\n').map(line => JSON.parse(line))
    .find(item => item.target?.name === 'gpu_lifetime' && item.executable)?.executable;
if (!wasm) throw new Error('GPU lifetime probe was not built');
execFileSync('wasm-bindgen', [wasm, '--target', 'web', '--out-name', 'probe', '--out-dir', out]);

const server = createServer(async (req, res) => {
    const type = new Map([['/probe.js', 'text/javascript'], ['/probe_bg.wasm', 'application/wasm']]).get(req.url);
    res.setHeader('Content-Type', type || 'text/html');
    if (!type) return res.end('<!doctype html>');
    res.end(await readFile(resolve(out, req.url.slice(1))));
});
server.listen(0, '127.0.0.1');
await once(server, 'listening');
let browser;
try {
    browser = await puppeteer.launch({
        executablePath: process.env.CHROME || puppeteer.executablePath(),
        headless: true,
        args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=swiftshader',
            '--use-vulkan=swiftshader', '--ignore-gpu-blocklist']
    });
    const page = await browser.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}/`);
    console.log(await page.evaluate(async () => {
        const live = new Set();
        let created = 0;
        const failures = [];
        for (const [method, proto] of [['createTexture', GPUTexture.prototype], ['createBuffer', GPUBuffer.prototype],
            ['createQuerySet', GPUQuerySet.prototype]]) {
            const create = GPUDevice.prototype[method];
            GPUDevice.prototype[method] = function(...args) {
                const object = create.apply(this, args);
                live.add(object);
                created++;
                return object;
            };
            const destroy = proto.destroy;
            proto.destroy = function() {
                if (!live.delete(this)) failures.push('Unexpected destroy: ' + this.label);
                return destroy.call(this);
            };
        }
        const { default: init, exercise } = await import('/probe.js');
        await init();
        let previous;
        let disposed = 0;
        await exercise(phase => {
            const labels = [...live].map(item => item.label);
            const hosts = labels.filter(label => label.startsWith('host-'));
            if (phase !== 'done' && hosts.length !== 2) failures.push('Host resource destroyed');
            if (phase === 'frame') {
                const canvas = [...live].filter(item => item.label === 'three-rs canvas');
                if (canvas.length !== 1 || live.has(previous)) failures.push('Canvas survived resize');
                previous = canvas[0];
            } else if (phase === 'nested') {
                if ([...live].some(item => item.label === 'three-rs render target' && item.width === 7)) {
                    failures.push('Old sampled target survived view eviction');
                }
                if (labels.filter(label => label === 'three-rs canvas').length !== 2 ||
                    !live.has(previous)) failures.push('Lost a live renderer');
            } else if (phase === 'frame-after-peer') {
                if (!live.has(previous) || labels.filter(label => label === 'three-rs canvas').length !== 1) {
                    failures.push('Peer disposal affected the surviving renderer');
                }
            } else if (phase === 'held') {
                if (live.size !== 4 || !labels.includes('held_readback') ||
                    ![...live].some(item => item instanceof GPUTexture && item.width === 8)) {
                    failures.push('Wrong retained handles: ' + labels);
                }
            } else if (phase === 'disposed') {
                disposed++;
                if (live.size !== 2) failures.push('Leaked at disposal: ' + labels);
            }
        });
        if (!disposed || live.size || failures.length) {
            throw new Error(JSON.stringify({ disposed, failures, remaining: [...live].map(item => item.label) }));
        }
        return { disposed, created, destroyed: created };
    }));
} finally {
    server.close();
    await browser?.close();
}
