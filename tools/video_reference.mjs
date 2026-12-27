// References for `tests/video_decode.rs`, from `examples/textures/sintel.mp4`:
//
// - `sintel.framecrc`: ffmpeg's checksum of every decoded frame, as planar
//   4:2:0. H.264 decoding is exact, so any conforming decoder gives these.
// - `sintel_3s.png`: the RGBA texels Chrome's `copyExternalImageToTexture()`
//   writes for `webgpu_materials_video` at 3 s, where three's e2e harness
//   freezes it. This is the one step no standard fixes: the YUV conversion.
//
// Usage: THREE_JS_DIR=... CHROME=... node tools/video_reference.mjs [out-dir]
// Needs `ffmpeg` on the path, and node_modules in the three.js checkout.

import { execFileSync } from 'child_process';
import fs from 'fs/promises';
import { createRequire } from 'module';
import path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const three = process.env.THREE_JS_DIR;
const here = path.dirname( fileURLToPath( import.meta.url ) );
const out = process.argv[ 2 ] ?? path.join( here, '../tests/fixtures/video' );

const load = file => import( pathToFileURL( file ).href );
const { default: puppeteer } = await load( createRequire( path.join( three, 'package.json' ) ).resolve( 'puppeteer-core' ) );
const { createServer } = await load( path.join( three, 'utils/server.js' ) );

const crc = execFileSync( 'ffmpeg', [ '-v', 'error', '-bitexact',
	'-i', path.join( three, 'examples/textures/sintel.mp4' ), '-map', '0:v', '-f', 'framecrc', '-' ] );
await fs.writeFile( path.join( out, 'sintel.framecrc' ), crc );

const server = createServer( { root: three } );
const port = await new Promise( resolve => server.listen( 0, '127.0.0.1', () => resolve( server.address().port ) ) );
const browser = await puppeteer.launch( {
	executablePath: process.env.CHROME,
	headless: 'new',
	args: [ '--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=vulkan', '--ignore-gpu-blocklist' ],
	defaultViewport: { width: 800, height: 500 }
} );

try {

	const page = await browser.newPage();
	await page.evaluateOnNewDocument( await fs.readFile( path.join( three, 'test/e2e/deterministic-injection.js' ), 'utf8' ) );
	await page.goto( `http://localhost:${ port }/examples/webgpu_materials_video.html`, { waitUntil: 'networkidle0' } );
	await page.waitForFunction( () => window._videosReady(), { polling: 100 } );

	const { time, width, height, texels } = await page.evaluate( async () => {

		const video = document.querySelector( 'video' );
		const [ width, height ] = [ video.videoWidth, video.videoHeight ];
		const device = await ( await navigator.gpu.requestAdapter() ).requestDevice();
		const texture = device.createTexture( {
			size: [ width, height ],
			format: 'rgba8unorm-srgb',
			usage: GPUTextureUsage.COPY_SRC | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT
		} );
		device.queue.copyExternalImageToTexture( { source: video }, { texture }, [ width, height ] );

		const bytesPerRow = Math.ceil( width * 4 / 256 ) * 256;
		const buffer = device.createBuffer( { size: bytesPerRow * height, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST } );
		const encoder = device.createCommandEncoder();
		encoder.copyTextureToBuffer( { texture }, { buffer, bytesPerRow }, [ width, height ] );
		device.queue.submit( [ encoder.finish() ] );
		await buffer.mapAsync( GPUMapMode.READ );

		const mapped = new Uint8Array( buffer.getMappedRange() );
		let texels = '';
		for ( let y = 0; y < height; y ++ ) {

			texels += String.fromCharCode( ...mapped.subarray( y * bytesPerRow, y * bytesPerRow + width * 4 ) );

		}

		return { time: video.currentTime, width, height, texels: btoa( texels ) };

	} );

	if ( time !== 3 ) throw new Error( `the page's video is at ${ time } s, not 3` );

	execFileSync( 'ffmpeg', [ '-v', 'error', '-y', '-bitexact',
		'-f', 'rawvideo', '-pix_fmt', 'rgba', '-s', `${ width }x${ height }`, '-i', '-',
		'-frames:v', '1', '-pix_fmt', 'rgb24', '-compression_level', '9', path.join( out, 'sintel_3s.png' ) ], { input: Buffer.from( texels, 'base64' ) } );

} finally {

	await browser.close();
	server.close();

}
