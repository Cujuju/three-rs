// What the `tools/addons_*_reference.mjs` oracles share. The addons import
// `three`, which resolves to the vendored build, so the oracles use it too.
// Rust's counterpart is `tests/support/oracle.rs`.
import path from 'node:path';
import { pathToFileURL } from 'node:url';

export const load = file => import( pathToFileURL( path.resolve( process.argv[ 2 ], file ) ) );
export const THREE = await load( 'build/three.module.js' );

export const vector = v => v ? v.toArray() : null;

// Lehmer's generator: every product is an exact double.
export function randomSource( seed ) {

	return () => ( seed = seed * 16807 % 2147483647 ) / 2147483647;

}

export const randomVector = ( random, scale ) => new THREE.Vector3(
	( random() - 0.5 ) * scale, ( random() - 0.5 ) * scale, ( random() - 0.5 ) * scale
);

export const times = ( n, fn ) => Array.from( { length: n }, ( _, i ) => fn( i ) );

export const print = result => process.stdout.write( JSON.stringify( result ) );
