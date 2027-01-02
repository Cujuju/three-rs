// Runs a format's cases in a page, for the loaders that need `DOMParser`.
//
// The browser is `CHROME`, or the one the vendor's puppeteer installs.

import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const here = import.meta.dirname;
const MIME = { '.js': 'text/javascript', '.mjs': 'text/javascript' };
const PAGE = `<!doctype html><title>exchange oracle</title>
<script type="importmap">{ "imports": { "three": "/build/three.module.js" } }</script>`;

// `/oracle/` is this directory, the rest the vendor tree.
function locate( THREE, url ) {

	const root = url.startsWith( '/oracle/' ) ? here : THREE;
	const file = path.join( root, url.replace( /^\/oracle\//, '/' ) );
	return file.startsWith( root + path.sep ) && fs.existsSync( file ) ? file : null;

}

export async function openPage( THREE ) {

	const server = http.createServer( ( request, response ) => {

		const url = decodeURIComponent( new URL( request.url, 'http://x' ).pathname );
		const file = url === '/' ? null : locate( THREE, url );
		if ( url === '/' ) response.writeHead( 200, { 'content-type': 'text/html' } ).end( PAGE );
		else if ( file === null ) response.writeHead( 404 ).end();
		else response.writeHead( 200, { 'content-type': MIME[ path.extname( file ) ] || 'application/octet-stream' } ).end( fs.readFileSync( file ) );

	} );
	await new Promise( ( resolve ) => server.listen( 0, '127.0.0.1', resolve ) );

	const { default: puppeteer } = await import( pathToFileURL( path.join( THREE, 'node_modules/puppeteer/lib/puppeteer/puppeteer.js' ) ).href );
	const browser = await puppeteer.launch( {
		executablePath: process.env.CHROME || await puppeteer.executablePath(),
		headless: true,
		args: [ '--no-sandbox' ],
	} );
	const page = await browser.newPage();
	await page.goto( `http://localhost:${ server.address().port }/`, { waitUntil: 'load' } );

	return {
		run: ( format ) => page.evaluate( async ( format ) => {

			const { run } = await import( '/oracle/run.mjs' );
			const missing = [];
			const vendor = {
				three: await import( 'three' ),
				addon: ( file ) => import( `/examples/jsm/${ file }` ),
				asset: async ( file ) => {

					const response = await fetch( `/examples/${ file }` );
					if ( ! response.ok ) missing.push( file );
					return new Uint8Array( await response.arrayBuffer() );

				},
			};
			const result = await run( await import( `/oracle/cases/${ format }.mjs` ), vendor );
			if ( missing.length > 0 ) throw new Error( `no such asset: ${ missing }` );
			return result;

		}, format ),
		close: async () => {

			await browser.close();
			server.close();

		},
	};

}
