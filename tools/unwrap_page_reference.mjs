#!/usr/bin/env node
// What `examples/webgpu_unwrap.html` shows beyond its graded frame, for
// `tests/unwrap_page.rs`: the atlas on its 2D canvas, and the views that are
// not the default.
//
// Usage:
//   THREE_JS_DIR=... CHROME=... node tools/unwrap_page_reference.mjs
//
// The page is served from the checkout with two changes: a line that marks the
// end of `drawAtlas()`, and the value `params.view` starts with. Writes, under
// tests/fixtures/webgpu_unwrap/:
//
//   atlas_<x>_<y>.png   256 x 256 texels of the canvas from each of CROPS.
//   view_<view>.png     the MODEL rectangle of the 800 x 500 page.
//
// and the whole canvas, not committed, to target/unwrap_atlas.png.

import path from 'node:path';
import fs from 'node:fs/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = path.resolve( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const vendor = process.env.THREE_JS_DIR || path.join( process.env.HOME, 'src/vendor/three.js' );
const load = ( file ) => import( pathToFileURL( path.join( vendor, file ) ).href );

const WIDTH = 800, HEIGHT = 500, CROP = 256;
// Thin charts, middling ones, large ones.
const CROPS = [ [ 0, 0 ], [ 896, 768 ], [ 640, 1664 ] ];

const name = 'webgpu_unwrap';
const source = await fs.readFile( path.join( vendor, `examples/${ name }.html` ), 'utf8' );
const drawn = 'context.fill( paths[ chart ] );\n\n\t\t\t\t}\n';
if ( ! source.includes( drawn ) ) throw new Error( `${ name }.html: drawAtlas() has changed` );
const view = "view: 'checker'";
if ( ! source.includes( view ) ) throw new Error( `${ name }.html: params have changed` );
const VIEWS = [ 'islands', 'density', 'original' ];
const MODEL = { x: 270, y: 90, width: 310, height: 360 };
let body;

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
	userDataDir: path.join( root, 'target/.unwrap-atlas-reference-profile' ),
} );

try {

	const page = await browser.newPage();
	page.on( 'pageerror', ( error ) => console.error( String( error ) ) );
	page.on( 'console', ( message ) => message.type() === 'error' && console.error( message.text() ) );
	await page.setRequestInterception( true );
	page.on( 'request', ( request ) => request.url() === url
		? request.respond( { status: 200, contentType: 'text/html; charset=utf-8', body } )
		: request.continue() );

	const out = path.join( root, 'tests/fixtures', name );
	await fs.mkdir( out, { recursive: true } );

	for ( const value of VIEWS ) {

		body = source
			.replace( view, `view: '${ value }'` )
			.replace( drawn, () => drawn + 'window.__drawn = true;\n' );
		await page.goto( url );
		await page.waitForFunction( () => window.__drawn === true, { timeout: 120000 } );
		// What test/e2e/clean-page.js hides.
		await page.addStyleTag( { content: '#info, .three-inspector, .three-loading { display: none !important; }' } );
		await new Promise( ( resolve ) => setTimeout( resolve, 2000 ) );
		await page.screenshot( { path: path.join( out, `view_${ value }.png` ), clip: MODEL } );

	}

	const crop = async ( x, y, size ) => {

		const png = await page.evaluate( ( x, y, size ) => {

			const canvas = document.createElement( 'canvas' );
			canvas.width = canvas.height = size;
			canvas.getContext( '2d' ).drawImage( document.getElementById( 'atlas' ), - x, - y );
			return canvas.toDataURL( 'image/png' );

		}, x, y, size );
		return Buffer.from( png.split( ',' )[ 1 ], 'base64' );

	};

	for ( const [ x, y ] of CROPS ) await fs.writeFile( path.join( out, `atlas_${ x }_${ y }.png` ), await crop( x, y, CROP ) );
	const size = await page.evaluate( () => document.getElementById( 'atlas' ).width );
	await fs.writeFile( path.join( root, 'target/unwrap_atlas.png' ), await crop( 0, 0, size ) );
	console.log( `${ VIEWS.length } views, canvas ${ size }` );

} finally {

	await browser.close();
	server.close();

}
