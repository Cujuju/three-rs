#!/usr/bin/env node
// Runs three.js' own `WebGPUTextureUtils.decompress()` in headless Chrome and
// prints, per case, the pixels of the `CanvasTexture` it returns.
//
//   node tools/webgpu_texture_utils_reference.mjs <three.js dir> [--software] \
//     > tests/fixtures/textures/decompress.json
//
// `tests/addons_webgpu_texture_utils.rs` builds the same blocks and compares.
// Chrome needs an adapter with `texture-compression-bc`; `--software` asks for
// SwiftShader's. The checkout is served read-only.

import fs from 'node:fs/promises';
import http from 'node:http';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const threeDir = path.resolve( process.argv[ 2 ] );
const software = process.argv.includes( '--software' );

const PAGE = `<!DOCTYPE html><meta charset="utf-8">
<script type="importmap">{ "imports": {
	"three": "/build/three.webgpu.js", "three/webgpu": "/build/three.webgpu.js",
	"three/tsl": "/build/three.tsl.js", "three/addons/": "/examples/jsm/"
} }</script>
<script type="module">
import * as THREE from 'three/webgpu';
import { decompress } from 'three/addons/utils/WebGPUTextureUtils.js';

const bc1 = color => [ color & 255, color >> 8, color & 255, color >> 8, 0, 0, 0, 0 ];
const bc3 = ( alpha, color ) => [ alpha, alpha, 0, 0, 0, 0, 0, 0, ...bc1( color ) ];
const corners = [ 0xf800, 0x07e0, 0x001f, 0xffff ].map( bc1 );
const { RGBA_S3TC_DXT1_Format: DXT1, RGBA_S3TC_DXT5_Format: DXT5 } = THREE;
const cases = {
	corners: [ corners, DXT1, '', Infinity ],
	srgb: [ Array( 4 ).fill( bc1( 0x8210 ) ), DXT1, 'srgb', Infinity ],
	alpha: [ Array( 4 ).fill( bc3( 51, 0xf800 ) ), DXT5, '', Infinity ],
	limited: [ corners, DXT1, '', 2 ],
};

window.run = async () => {

	const out = {};
	for ( const [ name, [ blocks, format, colorSpace, limit ] ] of Object.entries( cases ) ) {

		const mipmaps = [ { data: new Uint8Array( blocks.flat() ), width: 8, height: 8 } ];
		const map = new THREE.CompressedTexture( mipmaps, 8, 8, format );
		map.colorSpace = colorSpace;
		map.minFilter = THREE.LinearFilter;
		map.wrapS = THREE.RepeatWrapping;
		map.wrapT = THREE.MirroredRepeatWrapping;
		map.needsUpdate = true;
		const copy = await decompress( map, limit );
		const { width, height } = copy.image;
		out[ name ] = {
			width, height, flipY: copy.flipY, colorSpace: copy.colorSpace,
			keepsSampler: [ 'minFilter', 'magFilter', 'wrapS', 'wrapT' ].every( key => copy[ key ] === map[ key ] ),
			rgba: [ ...copy.image.getContext( '2d' ).getImageData( 0, 0, width, height ).data ],
		};

	}

	return out;

};
</script>`;

const TYPES = { '.js': 'text/javascript' };
const server = http.createServer( async ( req, res ) => {

	const { pathname } = new URL( req.url, 'http://localhost' );
	if ( pathname === '/' ) return res.writeHead( 200, { 'content-type': 'text/html' } ).end( PAGE );
	const file = path.join( threeDir, pathname );
	if ( ! file.startsWith( threeDir + path.sep ) ) return res.writeHead( 403 ).end();
	try {

		const body = await fs.readFile( file );
		res.writeHead( 200, { 'content-type': TYPES[ path.extname( file ) ] ?? 'application/octet-stream' } ).end( body );

	} catch {

		res.writeHead( 404 ).end();

	}

} );
await new Promise( resolve => server.listen( 0, '127.0.0.1', resolve ) );

const vendor = file => import( pathToFileURL( path.join( threeDir, 'node_modules', file ) ).href );
const { default: puppeteer } = await vendor( 'puppeteer/lib/puppeteer/puppeteer.js' );
const browser = await puppeteer.launch( {
	headless: true,
	// Puppeteer's own download unless CHROME names another.
	executablePath: process.env.CHROME || undefined,
	args: [
		'--enable-unsafe-webgpu', '--ignore-gpu-blocklist',
		...( software ? [ '--enable-features=Vulkan', '--use-angle=swiftshader', '--use-vulkan=swiftshader' ] : [] ),
	],
} );
try {

	const page = await browser.newPage();
	const errors = [];
	page.on( 'pageerror', error => errors.push( String( error ) ) );
	page.on( 'console', message => message.type() === 'error' && errors.push( message.text() ) );
	await page.goto( `http://localhost:${ server.address().port }/`, { waitUntil: 'load' } );
	const result = await page.evaluate( () => window.run() );
	// A missing favicon is the only request the page may lose.
	const real = errors.filter( error => ! error.includes( '404' ) );
	if ( real.length > 0 ) throw new Error( real.join( '\n' ) );
	console.log( JSON.stringify( result ) );

} finally {

	await browser.close();
	server.close();

}
