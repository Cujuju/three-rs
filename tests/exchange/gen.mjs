// Regenerates the oracles of `tests/loaders_exchange` from three.js' own
// loaders, so the Rust loaders are graded against the JavaScript ones rather
// than against themselves.
//
//     node tests/exchange/gen.mjs [format…]   # THREE_JS_DIR, or ~/src/vendor/three.js
//
// Each `cases/<format>.mjs` lists its inputs and writes `<format>.json`. An
// input is a vendor asset, named, or a synthetic one, recorded whole (`text`,
// or `hex` for a binary format, or a `file` of `files/`) so the Rust test parses the same bytes.
//
// A case three rejects, by throwing or through `console.error`, is recorded as
// `rejected`: the Rust loader has to return an error.
//
// `parse()` runs under node, where a resolve hook maps the bare specifier
// 'three' the loaders import to the built module; the vendor tree is
// untouched. A format whose `cases` module exports `browser` runs in a page.

import fs from 'node:fs';
import { registerHooks } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { openPage } from './page.mjs';
import { run } from './run.mjs';

const THREE = process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const url = ( file ) => pathToFileURL( path.join( THREE, file ) ).href;
registerHooks( {
	resolve: ( specifier, context, next ) => next( specifier === 'three' ? url( 'build/three.module.js' ) : specifier, context ),
} );

const vendor = {
	three: await import( 'three' ),
	addon: ( file, instance = '' ) => import( url( `examples/jsm/${ file }` ) + instance ),
	asset: ( file ) => fs.readFileSync( path.join( THREE, 'examples', file ) ),
	// A case for every file of a directory that has the extension.
	assets: ( directory, extension, parse ) => fs.readdirSync( path.join( THREE, 'examples', directory ) )
		.filter( ( name ) => name.endsWith( extension ) ).sort()
		.map( ( name ) => ( { name, asset: `${ directory }/${ name }`, parse } ) ),
	// One of `files/`.
	file: ( name ) => fs.readFileSync( path.join( import.meta.dirname, 'files', name ) ),
};

const here = import.meta.dirname;
const formats = process.argv.length > 2
	? process.argv.slice( 2 )
	: fs.readdirSync( path.join( here, 'cases' ) ).map( ( file ) => path.basename( file, '.mjs' ) );

let page = null;
for ( const format of formats ) {

	const module = await import( `./cases/${ format }.mjs` );
	if ( module.browser ) page ??= await openPage( THREE );
	const { oracle, reasons } = await ( module.browser ? page.run( format ) : run( module, vendor ) );
	if ( process.env.WHY ) console.log( reasons );

	const file = path.join( here, `${ format }.json` );
	// One case per line.
	const lines = Object.entries( oracle ).map( ( entry ) => entry.map( ( v ) => JSON.stringify( v ) ).join( ': ' ) );
	fs.writeFileSync( file, `{\n${ lines.join( ',\n' ) }\n}\n` );
	const rejected = Object.keys( oracle ).filter( ( name ) => oracle[ name ].rejected );
	console.log( `${ format }: ${ Object.keys( oracle ).length } cases, rejected: ${ rejected.join( ', ' ) || 'none' }` );

}

await page?.close();
