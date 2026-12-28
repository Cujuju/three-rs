// References for `tests/video_decode.rs`, from `examples/textures/sintel.mp4`
// and `pano.webm`:
//
// - `sintel.framecrc`, `pano.framecrc`: ffmpeg's checksum of every decoded
//   frame, as planar 4:2:0. H.264 and VP8 decoding are exact, so any conforming
//   decoder gives these.
// - `vp8_profile*.webm`, `vp8_profile*.framecrc`: streams libvpx encodes from a
//   generated picture, one for each VP8 bitstream version, for what the
//   panorama does not use, and libvpx's own decoding of them.
// - `sintel_3s.png`: the RGBA texels Chrome's `copyExternalImageToTexture()`
//   writes for `webgpu_materials_video` at 3 s, where three's e2e harness
//   freezes it. This is the one step no standard fixes: the YUV conversion.
// - `pano_0s.png`: the same for the frame `webgpu_video_panorama` is frozen at,
//   rows 500 to 563 of it.
//
// Usage: THREE_JS_DIR=... CHROME=... node tools/video_reference.mjs [out-dir]
// Needs `ffmpeg` on the path, and node_modules in the three.js checkout.

import { execFileSync } from 'child_process';
import fs from 'fs/promises';
import { createRequire } from 'module';
import os from 'os';
import path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const three = process.env.THREE_JS_DIR;
const here = path.dirname( fileURLToPath( import.meta.url ) );
const out = process.argv[ 2 ] ?? path.join( here, '../tests/fixtures/video' );

const load = file => import( pathToFileURL( file ).href );
const { default: puppeteer } = await load( createRequire( path.join( three, 'package.json' ) ).resolve( 'puppeteer-core' ) );
const { createServer } = await load( path.join( three, 'utils/server.js' ) );

const ffmpeg = ( ...args ) => execFileSync( 'ffmpeg', [ '-v', 'error', '-y', '-bitexact', ...args ] );

for ( const file of [ 'sintel.mp4', 'pano.webm' ] ) {

	ffmpeg( '-i', path.join( three, 'examples/textures', file ), '-map', '0:v',
		'-f', 'framecrc', path.join( out, file.replace( /\.\w+$/, '.framecrc' ) ) );

}

for ( let profile = 0; profile < 4; profile ++ ) {

	const file = path.join( out, `vp8_profile${ profile }` );
	const log = path.join( os.tmpdir(), `vp8_profile${ profile }` );

	// Hidden frames take two passes: the encoder has to have seen what follows.
	for ( const pass of [ 1, 2 ] ) {

		ffmpeg( '-f', 'lavfi', '-i', 'testsrc2=size=182x134:rate=25',
			'-frames:v', '40', '-pix_fmt', 'yuv420p', '-c:v', 'libvpx', '-profile:v', profile, '-b:v', '100k', '-g', '30',
			'-auto-alt-ref', '1', '-lag-in-frames', '25', '-arnr-maxframes', '7', '-slices', 1 << profile, '-threads', '1',
			'-pass', pass, '-passlogfile', log, file + '.webm' );

	}

	ffmpeg( '-c:v', 'libvpx', '-i', file + '.webm', '-f', 'framecrc', file + '.framecrc' );

}

const server = createServer( { root: three } );
const port = await new Promise( resolve => server.listen( 0, '127.0.0.1', () => resolve( server.address().port ) ) );
const browser = await puppeteer.launch( {
	executablePath: process.env.CHROME,
	headless: 'new',
	args: [ '--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=vulkan', '--ignore-gpu-blocklist' ],
	defaultViewport: { width: 800, height: 500 }
} );

// The page's video as Chrome uploads it, `rows` of it from `top`.
async function texels( name, ready, expected, file, top, rows ) {

	const page = await browser.newPage();
	await page.evaluateOnNewDocument( await fs.readFile( path.join( three, 'test/e2e/deterministic-injection.js' ), 'utf8' ) );
	await page.goto( `http://localhost:${ port }/examples/${ name }.html`, { waitUntil: 'networkidle0' } );
	await page.waitForFunction( ready, { polling: 100 } );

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

	if ( time !== expected ) throw new Error( `the page's video is at ${ time } s, not ${ expected }` );

	execFileSync( 'ffmpeg', [ '-v', 'error', '-y', '-bitexact',
		'-f', 'rawvideo', '-pix_fmt', 'rgba', '-s', `${ width }x${ height }`, '-i', '-',
		'-vf', `crop=${ width }:${ rows ?? height }:0:${ top }`,
		'-frames:v', '1', '-pix_fmt', 'rgb24', '-compression_level', '9', path.join( out, file ) ], { input: Buffer.from( texels, 'base64' ) } );
	await page.close();

}

try {

	await texels( 'webgpu_materials_video', () => window._videosReady(), 3, 'sintel_3s.png', 0 );
	// A stream whose first frame is shown from 40 ms.
	await texels( 'webgpu_video_panorama', () => document.querySelector( 'video' ).currentTime > 0, 0.04, 'pano_0s.png', 500, 64 );

} finally {

	await browser.close();
	server.close();

}
