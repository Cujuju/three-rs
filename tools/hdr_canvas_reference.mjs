#!/usr/bin/env node
// The half-float canvas three.js draws for `examples/webgpu_hdr.html`, which a
// screenshot cannot hold: everything the page draws is above 1. Written for
// `tests/hdr_canvas_frames.rs`.
//
// Usage:
//   THREE_JS_DIR=... CHROME=... node tools/hdr_canvas_reference.mjs
//
// The page is served from the checkout with one change: its animation loop
// calls the page's own `onPointerMove()` before each frame of FRAMES and
// copies the canvas texture to a buffer after it. Writes
// tests/fixtures/webgpu_hdr/canvas.bin: for each frame, for each STEPth row
// and column of the 800x500 canvas (starting at STEP / 2), the red and the
// alpha channel as little-endian float16 bits. Red, green and blue are equal
// everywhere on this page, which the script checks.

import path from 'node:path';
import fs from 'node:fs/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = path.resolve( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const vendor = process.env.THREE_JS_DIR || path.join( process.env.HOME, 'src/vendor/three.js' );
const load = ( file ) => import( pathToFileURL( path.join( vendor, file ) ).href );

const WIDTH = 800, HEIGHT = 500, STEP = 10;
// `null` leaves the brush where it is.
const FRAMES = [ null, [ 400, 250 ], [ 430, 240 ], null ];

const LOOP = `
	const frames = ${ JSON.stringify( FRAMES ) };
	const buffers = [];
	renderer.setAnimationLoop( () => {

		if ( buffers.length === frames.length ) return;

		const at = frames[ buffers.length ];
		if ( at !== null ) onPointerMove( { clientX: at[ 0 ], clientY: at[ 1 ] } );
		renderPipeline.render();

		const device = renderer.backend.device;
		const canvas = renderer.domElement.getContext( 'webgpu' ).getCurrentTexture();
		if ( canvas.format !== 'rgba16float' ) throw new Error( canvas.format );
		const bytesPerRow = canvas.width * 8;
		const buffer = device.createBuffer( { size: bytesPerRow * canvas.height, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ } );
		const encoder = device.createCommandEncoder();
		encoder.copyTextureToBuffer( { texture: canvas }, { buffer, bytesPerRow }, [ canvas.width, canvas.height ] );
		device.queue.submit( [ encoder.finish() ] );
		buffers.push( buffer );

		if ( buffers.length === frames.length ) window.__done = Promise.all( buffers.map( async ( b ) => {

			await b.mapAsync( GPUMapMode.READ );
			const texels = new Uint16Array( b.getMappedRange() );
			const out = [];
			for ( let y = ${ STEP / 2 }; y < canvas.height; y += ${ STEP } ) {

				for ( let x = ${ STEP / 2 }; x < canvas.width; x += ${ STEP } ) {

					const i = ( y * canvas.width + x ) * 4;
					if ( texels[ i ] !== texels[ i + 1 ] || texels[ i ] !== texels[ i + 2 ] ) throw new Error( 'not grey' );
					out.push( texels[ i ], texels[ i + 3 ] );

				}

			}

			return out;

		} ) );

	} );
`;

const source = await fs.readFile( path.join( vendor, 'examples/webgpu_hdr.html' ), 'utf8' );
const loop = /renderer\.setAnimationLoop\( async \(\) => \{\s*renderPipeline\.render\(\);\s*\} \);/;
if ( ! loop.test( source ) ) throw new Error( 'webgpu_hdr.html: the animation loop has changed' );
const body = source.replace( loop, () => LOOP );

const { default: puppeteer } = await load( 'node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js' );
const { createServer } = await load( 'utils/server.js' );

const server = createServer( { root: vendor } );
const port = await new Promise( ( resolve ) => server.listen( 0, '127.0.0.1', () => resolve( server.address().port ) ) );
const url = `http://localhost:${ port }/examples/webgpu_hdr.html`;

const browser = await puppeteer.launch( {
	executablePath: process.env.CHROME,
	headless: 'new',
	// tools/dump-webgpu.mjs' flags.
	args: process.platform === 'darwin' ? [ '--enable-unsafe-webgpu' ] : [
		'--hide-scrollbars', '--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=vulkan',
		'--ignore-gpu-blocklist', '--disable-gpu-driver-bug-workarounds', '--disable-gpu-watchdog', '--no-sandbox',
	],
	defaultViewport: { width: WIDTH, height: HEIGHT },
	userDataDir: path.join( root, 'target/.hdr-canvas-reference-profile' ),
} );

try {

	const page = await browser.newPage();
	page.on( 'pageerror', ( error ) => console.error( String( error ) ) );
	page.on( 'console', ( message ) => message.type() === 'error' && console.error( message.text() ) );
	await page.setRequestInterception( true );
	page.on( 'request', ( request ) => request.url() === url
		? request.respond( { status: 200, contentType: 'text/html; charset=utf-8', body } )
		: request.continue() );
	await page.goto( url );
	await page.waitForFunction( () => window.__done !== undefined, { timeout: 60000 } );
	const frames = await page.evaluate( () => window.__done );

	const out = path.join( root, 'tests/fixtures/webgpu_hdr' );
	await fs.mkdir( out, { recursive: true } );
	const bits = Uint16Array.from( frames.flat() );
	await fs.writeFile( path.join( out, 'canvas.bin' ), Buffer.from( bits.buffer ) );
	console.log( `${ frames.length } frames of ${ frames[ 0 ].length / 2 } texels` );

} finally {

	await browser.close();
	server.close();

}
