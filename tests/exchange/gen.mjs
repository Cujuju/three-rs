// Regenerates the oracles of `tests/loaders_exchange` from three.js' own
// loaders, so the Rust loaders are graded against the JavaScript ones rather
// than against themselves.
//
//     node tests/exchange/gen.mjs [format…]   # THREE_JS_DIR, or ~/src/vendor/three.js
//
// Each `cases/<format>.mjs` lists its inputs and writes `<format>.json`. An
// input is a vendor asset, named, or a synthetic one, recorded whole (`text`,
// or `hex` for a binary format) so the Rust test parses the same bytes.
//
// A case three rejects, by throwing or through `console.error`, is recorded as
// `rejected`: the Rust loader has to return an error.
//
// `parse()` runs under node. The loaders import the bare specifier 'three',
// which a resolve hook maps to the built module; the vendor tree is untouched.

import fs from 'node:fs';
import { registerHooks } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const THREE = process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const url = ( file ) => pathToFileURL( path.join( THREE, file ) ).href;
registerHooks( {
	resolve: ( specifier, context, next ) => next( specifier === 'three' ? url( 'build/three.module.js' ) : specifier, context ),
} );

const vendor = {
	three: await import( 'three' ),
	addon: ( file ) => import( url( `examples/jsm/${ file }` ) ),
	asset: ( file ) => fs.readFileSync( path.join( THREE, 'examples', file ) ),
};

// Warnings about skipped input are noise here.
console.warn = () => {};

const here = import.meta.dirname;
const formats = process.argv.length > 2
	? process.argv.slice( 2 )
	: fs.readdirSync( path.join( here, 'cases' ) ).map( ( file ) => path.basename( file, '.mjs' ) );

for ( const format of formats ) {

	const { binary, cases } = await import( `./cases/${ format }.mjs` );
	const oracle = {};
	for ( const { name, asset, input, options = {}, parse } of await cases( vendor ) ) {

		const bytes = asset ? vendor.asset( asset ) : Buffer.from( input );
		const data = binary ? new Uint8Array( bytes ).buffer : bytes.toString( 'utf8' );
		const entry = asset ? { asset } : binary ? { hex: bytes.toString( 'hex' ) } : { text: input };
		entry.options = options;

		const { error } = console;
		let rejected = false;
		console.error = () => rejected = true;
		let want;
		try {

			want = await parse( data, options );

		} catch ( e ) {

			if ( process.env.WHY ) console.log( name, e.message );
			rejected = true;

		} finally {

			console.error = error;

		}

		if ( rejected ) entry.rejected = true;
		else entry.want = want;
		oracle[ name ] = entry;

	}

	const file = path.join( here, `${ format }.json` );
	// One case per line.
	const lines = Object.entries( oracle ).map( ( entry ) => entry.map( ( v ) => JSON.stringify( v ) ).join( ': ' ) );
	fs.writeFileSync( file, `{\n${ lines.join( ',\n' ) }\n}\n` );
	const rejected = Object.keys( oracle ).filter( ( name ) => oracle[ name ].rejected );
	console.log( `${ format }: ${ Object.keys( oracle ).length } cases, rejected: ${ rejected.join( ', ' ) || 'none' }` );

}
