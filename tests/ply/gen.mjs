// Regenerates `oracle.json` from three.js' own `PLYLoader`, so
// `tests/loaders_ply.rs` grades the Rust loader against the JavaScript one
// rather than against itself.
//
//     node tests/ply/gen.mjs            # THREE_JS_DIR, or ~/src/vendor/three.js
//
// `parse()` is pure CPU work, so it runs under node. `PLYLoader.js` imports
// from the bare specifier 'three', so it is copied to a temp file with that
// import rewritten to the built module (as `tests/obj/gen.mjs` does). Nothing
// in the vendor tree is touched.
//
// Every attribute is recorded as its array type, item size, `normalized`,
// count, an FNV-1a-64 over its bytes and its first values. A `Float64Array`
// is recorded as the `Float32Array` of it, which is what the port stores.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const THREE = process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const build = pathToFileURL( path.join( THREE, 'build/three.module.js' ) ).href;

const tmp = fs.mkdtempSync( path.join( os.tmpdir(), 'ply-oracle-' ) );
const patched = path.join( tmp, 'PLYLoader.mjs' );
fs.writeFileSync( patched, fs.readFileSync( path.join( THREE, 'examples/jsm/loaders/PLYLoader.js' ), 'utf8' )
	.replace( "from 'three'", `from '${ build }'` ) );
const { PLYLoader } = await import( pathToFileURL( patched ).href );

// "unhandled" header lines and computeBoundingSphere()'s NaN are noise here.
console.log = console.error = console.warn = () => {};

function fnv1a64( bytes ) {

	let h = 0xcbf29ce484222325n;
	const p = 0x100000001b3n;
	const m = ( 1n << 64n ) - 1n;
	for ( let i = 0; i < bytes.length; i ++ ) h = ( ( h ^ BigInt( bytes[ i ] ) ) * p ) & m;
	return h.toString( 16 ).padStart( 16, '0' );

}

function describeArray( source ) {

	const array = source instanceof Float64Array ? new Float32Array( source ) : source;
	return {
		type: source.constructor.name,
		hash: fnv1a64( new Uint8Array( array.buffer, array.byteOffset, array.byteLength ) ),
		// JSON has no NaN.
		head: Array.from( array.slice( 0, 12 ), ( v ) => Number.isNaN( v ) ? 'NaN' : v ),
	};

}

function describe( data, options = {} ) {

	const loader = new PLYLoader();
	if ( options.names ) loader.setPropertyNameMapping( options.names );
	if ( options.custom ) loader.setCustomPropertyNameMapping( options.custom );

	let geometry;
	try {

		geometry = loader.parse( data );

	} catch ( e ) {

		return { throws: String( e ) };

	}

	const attributes = {};
	for ( const [ name, a ] of Object.entries( geometry.attributes ) ) {

		attributes[ name ] = { itemSize: a.itemSize, normalized: a.normalized, count: a.count, ...describeArray( a.array ) };

	}

	return { index: geometry.index && describeArray( geometry.index.array ), attributes };

}

function arrayBuffer( bytes ) {

	return Uint8Array.from( bytes ).buffer;

}

const triangle = '0 0 0\n1 0 0\n0 1 0\n';
const xyz = 'property float x\nproperty float y\nproperty float z\n';
const list = 'property list uchar int vertex_indices\n';

const synthetic = {
	quad_and_ngon: { text: `ply\nformat ascii 1.0\ncomment made by hand\nobj_info nothing\nelement vertex 5\n${ xyz }element face 3\n${ list }end_header\n0 0 0\n1 0 0\n1 1 0\n0 1 0\n-1 1 0\n4 0 1 2 3\n5 0 1 2 3 4\n3 2 1 0\n` },
	vertex_index_and_crlf: { text: `ply\nformat ascii 1.0\nelement vertex 3\n${ xyz }element face 1\nproperty list uchar int vertex_index\nend_header\n${ triangle }3 0 1 2\n`.replaceAll( '\n', '\r\n' ) },
	cr_only: { text: `ply\nformat ascii 1.0\nelement vertex 3\n${ xyz }element face 1\n${ list }end_header\n${ triangle }3 0 1 2\n`.replaceAll( '\n', '\r' ) },
	aliases_and_types: { text: 'ply\nformat ascii 1.0\nelement vertex 2\nproperty short px\nproperty short py\nproperty short pz\nproperty double normalx\nproperty double normaly\nproperty double normalz\nproperty float texture_u\nproperty float texture_v\nproperty ushort diffuse_red\nproperty ushort diffuse_green\nproperty ushort diffuse_blue\nend_header\n-32768 7.9 40000 0.1 0.2 0.3 0.25 0.75 65535 32768 100\n1 2 3 0 0 1 1 0 0 1 2\n' },
	float_colors: { text: `ply\nformat ascii 1.0\nelement vertex 2\n${ xyz }property float r\nproperty float g\nproperty float b\nend_header\n0 0 0 1 0.5 0.01\n1 1 1 0.2 0.04045 2\n` },
	uchar_colors: { text: `ply\nformat ascii 1.0\nelement vertex 3\n${ xyz }property uchar red\nproperty uchar green\nproperty uchar blue\nproperty uchar alpha\nend_header\n0 0 0 255 128 64 255\n1 1 1 0 1 2 0\n2 2 2 13 77 254 9\n` },
	face_uvs_and_colors: { text: `ply\nformat ascii 1.0\nelement vertex 4\n${ xyz }element face 2\n${ list }property list uchar float texcoord\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n0 0 0\n1 0 0\n1 1 0\n0 1 0\n4 0 1 2 3 8 0 0 1 0 1 1 0 1 200 100 50\n3 0 1 2 6 .1 .2 .3 .4 .5 .6 10 20 30\n` },
	truncated_ascii: { text: `ply\nformat ascii 1.0\nelement vertex 3\n${ xyz }element face 1\n${ list }end_header\n0 0 0\n1 0 0\n0 1\n` },
	empty_body: { text: `ply\nformat ascii 1.0\nelement vertex 0\n${ xyz }end_header\n` },
	not_a_ply: { text: 'solid cube\n' },
	malformed_numbers: { text: `ply\nformat ascii 1.0\nmystery line\nelement vertex 2\n${ xyz }end_header\n1e1 .5 -x\n1.5.5 2abc +3\n` },
	property_before_element: { text: `ply\nformat ascii 1.0\n${ xyz }end_header\n` },
	face_without_indices: { text: `ply\nformat ascii 1.0\nelement vertex 1\n${ xyz }element face 1\nproperty list uchar int corners\nend_header\n0 0 0\n3 0 0 0\n` },
	custom: {
		text: `ply\nformat ascii 1.0\nelement vertex 2\n${ xyz }property uchar tag\nproperty uchar tag2\nproperty float weight\nproperty float altred\nproperty float green\nproperty float blue\nend_header\n0 0 0 1 2 .5 1 1 1\n1 1 1 3 4 .75 .5 .5 .5\n`,
		names: { altred: 'red' },
		custom: { tags: [ 'tag', 'tag2' ], mixed: [ 'tag', 'weight' ], missing: [ 'weight', 'nowhere' ] },
	},
};

// Every scalar type, both endiannesses, and a truncated file.
function binary( little ) {

	const header = Buffer.from( `ply\nformat binary_${ little ? 'little' : 'big' }_endian 1.0\nelement vertex 3\nproperty float32 x\nproperty float32 y\nproperty float32 z\nproperty int8 a\nproperty uint8 b\nproperty int16 c\nproperty uint16 d\nproperty int32 e\nproperty uint32 f\nproperty float64 g\nelement face 1\nproperty list uint16 uint32 vertex_indices\nend_header\n` );
	const body = Buffer.alloc( 3 * 34 + 14 );
	const v = new DataView( body.buffer, body.byteOffset, body.length );
	let at = 0;
	for ( let i = 0; i < 3; i ++ ) {

		for ( const x of [ i, i * .1, - i ] ) v.setFloat32( at, x, little ), at += 4;
		v.setInt8( at, - 3 * i ); at += 1;
		v.setUint8( at, 200 + i ); at += 1;
		v.setInt16( at, - 3000 * i, little ); at += 2;
		v.setUint16( at, 60000 + i, little ); at += 2;
		v.setInt32( at, - 300000 * i, little ); at += 4;
		v.setUint32( at, 4000000000 + i, little ); at += 4;
		v.setFloat64( at, Math.PI * i, little ); at += 8;

	}

	v.setUint16( at, 3, little ); at += 2;
	for ( const i of [ 2, 1, 0 ] ) v.setUint32( at, i, little ), at += 4;
	return Buffer.concat( [ header, body.subarray( 0, at ) ] );

}

const scalars = { a: [ 'a' ], b: [ 'b' ], c: [ 'c' ], d: [ 'd' ], e: [ 'e' ], f: [ 'f' ], g: [ 'g', 'g' ] };
const binaries = {
	little: { bytes: [ ...binary( true ) ], custom: scalars },
	big: { bytes: [ ...binary( false ) ], custom: scalars },
	truncated: { bytes: [ ...binary( true ).subarray( 0, - 3 ) ], custom: scalars },
};

const models = [ 'ascii/dolphins.ply', 'ascii/dolphins_colored.ply', 'binary/dolphins_be.ply', 'binary/dolphins_le.ply', 'binary/Lucy100k.ply' ];

const oracle = {
	models: Object.fromEntries( models.map( ( name ) => [ name, describe( arrayBuffer( fs.readFileSync( path.join( THREE, 'examples/models/ply', name ) ) ) ) ] ) ),
	synthetic: Object.fromEntries( Object.entries( synthetic ).map( ( [ name, c ] ) => [ name, {
		...c,
		fromBuffer: describe( arrayBuffer( Buffer.from( c.text ) ), c ),
		fromString: describe( c.text, c ),
	} ] ) ),
	binary: Object.fromEntries( Object.entries( binaries ).map( ( [ name, c ] ) => [ name, { ...c, want: describe( arrayBuffer( c.bytes ), c ) } ] ) ),
};

fs.writeFileSync( new URL( './oracle.json', import.meta.url ), JSON.stringify( oracle, null, '\t' ).replace( /\[[\s\d.,e+-]*\]/g, ( a ) => a.replace( /\s+/g, ' ' ) ) + '\n' );
fs.rmSync( tmp, { recursive: true } );
