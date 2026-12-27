#!/usr/bin/env node
// The canvas three.js draws for `examples/webgpu_loader_texture_ktx2.html`,
// without the page around it: most of the page's screenshot is text, and only
// three of its sixteen textures are on the first screen. Written for
// `tests/loader_texture_ktx2_frames.rs`.
//
// Usage:
//   THREE_JS_DIR=... CHROME=... node tools/loader_texture_ktx2_reference.mjs
//
// The page is served from the checkout with one change: in place of starting
// the animation loop it exposes a function that scrolls the window, runs the
// page's own `animate()` and reads the canvas. Writes, under
// tests/fixtures/webgpu_loader_texture_ktx2/, one PNG for each of SCROLLS, and
// layout.json: each texture's file, colour space and `getBoundingClientRect()`
// with the window unscrolled, and the page's height. A texture the browser
// cannot sample is not on the list, as on the page.

import path from 'node:path';
import fs from 'node:fs/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = path.resolve( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const vendor = process.env.THREE_JS_DIR || path.join( process.env.HOME, 'src/vendor/three.js' );
const load = ( file ) => import( pathToFileURL( path.join( vendor, file ) ).href );

const WIDTH = 800, HEIGHT = 500;
// The first screen, then far enough that every texture is on a screen once.
const SCROLLS = [ 0, 450, 850, 1300, 1600, 2200 ];

const HOOK = `
	window.__frame = ( y ) => {

		window.scrollTo( 0, y );
		animate();
		return { y: window.scrollY, png: canvas.toDataURL( 'image/png' ) };

	};
	window.__layout = {
		height: document.documentElement.scrollHeight,
		textures: scenes.map( ( scene ) => {

			const { left, top, width, height } = scene.userData.element.getBoundingClientRect();
			const [ file, space ] = scene.userData.element.nextSibling.innerText.split( '\\n' );
			return { file: file.slice( 6 ), colorSpace: space.slice( 12 ), left, top, width, height };

		} )
	};
`;

const name = 'webgpu_loader_texture_ktx2';
const source = await fs.readFile( path.join( vendor, `examples/${ name }.html` ), 'utf8' );
const loop = 'renderer.setAnimationLoop( animate );';
if ( ! source.includes( loop ) ) throw new Error( `${ name }.html: the animation loop has changed` );
const body = source.replace( loop, () => HOOK );

const { default: puppeteer } = await load( 'node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js' );
const { createServer } = await load( 'utils/server.js' );

const server = createServer( { root: vendor } );
const port = await new Promise( ( resolve ) => server.listen( 0, '127.0.0.1', () => resolve( server.address().port ) ) );
const url = `http://localhost:${ port }/examples/${ name }.html`;

const browser = await puppeteer.launch( {
	executablePath: process.env.CHROME,
	headless: 'new',
	// tools/dump-webgpu.mjs' flags.
	args: process.platform === 'darwin' ? [ '--enable-unsafe-webgpu', '--hide-scrollbars' ] : [
		'--hide-scrollbars', '--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=vulkan',
		'--ignore-gpu-blocklist', '--disable-gpu-driver-bug-workarounds', '--disable-gpu-watchdog', '--no-sandbox',
	],
	defaultViewport: { width: WIDTH, height: HEIGHT },
	userDataDir: path.join( root, 'target/.loader-texture-ktx2-reference-profile' ),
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
	await page.waitForFunction( () => window.__layout !== undefined, { timeout: 60000 } );

	const out = path.join( root, 'tests/fixtures', name );
	await fs.mkdir( out, { recursive: true } );
	const layout = await page.evaluate( () => window.__layout );
	layout.scrolls = [];

	for ( const y of SCROLLS ) {

		const frame = await page.evaluate( ( y ) => window.__frame( y ), y );
		layout.scrolls.push( frame.y );
		await fs.writeFile( path.join( out, `scroll_${ frame.y }.png` ), Buffer.from( frame.png.split( ',' )[ 1 ], 'base64' ) );

	}

	await fs.writeFile( path.join( out, 'layout.json' ), JSON.stringify( layout, null, '\t' ) + '\n' );
	console.log( `${ layout.textures.length } textures, page height ${ layout.height }, scrolls ${ layout.scrolls }` );

} finally {

	await browser.close();
	server.close();

}
