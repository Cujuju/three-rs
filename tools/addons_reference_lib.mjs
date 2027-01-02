// What the `tools/addons_*_reference.mjs` oracles share. The addons import
// `three`, which resolves to the vendored build, so the oracles use it too.
// Rust's counterpart is `tests/support/oracle.rs`.
import path from 'node:path';
import { pathToFileURL } from 'node:url';

export const load = file => import( pathToFileURL( path.resolve( process.argv[ 2 ], file ) ) );
export const THREE = await load( 'build/three.module.js' );

const KINDS = new Map( [
	[ Float32Array, 'F32' ], [ Int8Array, 'I8' ], [ Uint8Array, 'U8' ],
	[ Uint8ClampedArray, 'U8Clamped' ], [ Int16Array, 'I16' ], [ Uint16Array, 'U16' ],
	[ Int32Array, 'I32' ], [ Uint32Array, 'U32' ],
] );

// The first console.error message, or null.
let firstError = null;
console.error = ( ...args ) => firstError ??= args.join( ' ' );
console.log = console.warn = () => {};

export function errorOf( fn ) {

	firstError = null;
	fn();
	return firstError;

}

export const vector = v => v ? v.toArray() : null;

export const attribute = a => a ? {
	kind: KINDS.get( a.array.constructor ),
	itemSize: a.itemSize,
	normalized: a.normalized,
	array: Array.from( a.array ),
} : null;

const mapValues = ( object, fn ) => Object.fromEntries(
	Object.entries( object ).map( ( [ key, value ] ) => [ key, fn( value ) ] )
);

export const geometry = g => ( {
	index: attribute( g.index ),
	attributes: mapValues( g.attributes, attribute ),
	morphAttributes: mapValues( g.morphAttributes, targets => targets.map( attribute ) ),
	groups: g.groups.map( ( { start, count, materialIndex } ) => [ start, count, materialIndex ?? 0 ] ),
} );

// Lehmer's generator: every product is an exact double.
export function randomSource( seed ) {

	return () => ( seed = seed * 16807 % 2147483647 ) / 2147483647;

}

export const randomVector = ( random, scale ) => new THREE.Vector3(
	( random() - 0.5 ) * scale, ( random() - 0.5 ) * scale, ( random() - 0.5 ) * scale
);

export const times = ( n, fn ) => Array.from( { length: n }, ( _, i ) => fn( i ) );

export const print = result => process.stdout.write( JSON.stringify( result ) );
