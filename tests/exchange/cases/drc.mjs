import fs from 'node:fs';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

import { geometry } from '../describe.mjs';

export const binary = true;

const POSITION = 0, NORMAL = 1, COLOR = 2, TEX_COORD = 3, GENERIC = 4;
// Draco's `DataType`, and how to write one value of it.
const INT8 = [ 1, 1, 'writeInt8' ], UINT8 = [ 2, 1, 'writeUInt8' ], UINT16 = [ 4, 2, 'writeUInt16LE' ], FLOAT32 = [ 9, 4, 'writeFloatLE' ];

// A sequentially encoded, uncompressed Draco 2.2 file. Counts stay below 128,
// where a varint is one byte.
function drc( { faces = null, points = 3, attributes, type = faces ? 1 : 0 } ) {

	const values = ( [ , size, write ], list ) => Buffer.concat( list.map( ( v ) => {

		const b = Buffer.alloc( size );
		b[ write ]( v );
		return b;

	} ) );
	const count = Buffer.alloc( 4 );
	count.writeInt32LE( points );
	return Buffer.concat( [
		Buffer.from( 'DRACO' ),
		Buffer.from( [ 2, faces ? 2 : 3, type, 0, 0, 0 ] ),
		faces ? Buffer.from( [ faces.length / 3, points, 1, ...faces ] ) : count,
		Buffer.from( [ 1, attributes.length ] ),
		...attributes.map( ( { semantic, format, size, normalized = false }, id ) =>
			Buffer.from( [ semantic, format[ 0 ], size, Number( normalized ), id ] ) ),
		Buffer.alloc( attributes.length ),
		...attributes.map( ( { format, data } ) => values( format, data ) ),
	] );

}

// The worker's body, in this thread, on the plain JavaScript decoder.
async function decoder( addon ) {

	const file = fileURLToPath( ( await import.meta.resolve( 'three' ) ).replace( /build\/.*/, 'examples/jsm/libs/draco/draco_decoder.js' ) );
	Object.assign( globalThis, { require: createRequire( file ), __filename: file, __dirname: file.replace( /\/[^/]*$/, '' ) } );
	vm.runInThisContext( fs.readFileSync( file, 'utf8' ), { filename: file } );

	const { DRACOLoader } = await addon( 'loaders/DRACOLoader.js' );
	const source = fs.readFileSync( fileURLToPath( import.meta.resolve( 'three' ).replace( /build\/.*/, 'examples/jsm/loaders/DRACOLoader.js' ) ), 'utf8' );
	let reply;
	Object.assign( globalThis, { self: globalThis, onmessage: null, postMessage: ( message ) => reply( message ) } );
	vm.runInThisContext( `( ${ source.slice( source.indexOf( 'function DRACOWorker()' ), source.lastIndexOf( 'export {' ) ) } )` )();
	const worker = globalThis.onmessage;
	worker( { data: { type: 'init', decoderConfig: {} } } );

	DRACOLoader.prototype.decodeGeometry = async function ( buffer, taskConfig ) {

		const message = await new Promise( ( resolve ) => {

			reply = resolve;
			worker( { data: { type: 'decode', id: 1, taskConfig, buffer } } );

		} );
		if ( message.type === 'error' ) throw new Error( message.error );
		return this._createGeometry( message.geometry );

	};
	return new DRACOLoader();

}

export const cases = async ( { addon } ) => {

	const loader = await decoder( addon );
	const parse = async ( data ) => geometry( await new Promise( ( resolve, reject ) => loader.parse( data, resolve, reject ) ) );

	const position = { semantic: POSITION, format: FLOAT32, size: 3, data: [ 0, 0, 0, 1, 0.5, 0, 0, 1, - 2 ] };
	const normal = { semantic: NORMAL, format: INT8, size: 3, normalized: true, data: [ 0, 0, 127, 127, 0, 0, 0, - 127, 0 ] };
	const uv = { semantic: TEX_COORD, format: UINT16, size: 2, normalized: true, data: [ 0, 65535, 100, 200, 32768, 1 ] };
	const rgba = { semantic: COLOR, format: UINT8, size: 4, normalized: true, data: [ 255, 128, 0, 128, 3, 60, 200, 0, 1, 2, 3, 255 ] };
	const color = ( size, data ) => ( { semantic: COLOR, format: FLOAT32, size, data } );
	const faces = [ 0, 1, 2, 2, 1, 0 ];
	const mesh = drc( { faces, attributes: [ position ] } );

	return [
		{ name: 'bunny', asset: 'models/draco/bunny.drc', parse },
		{ name: 'mesh', input: mesh, parse },
		{ name: 'every_attribute', input: drc( { faces, attributes: [ uv, rgba, normal, position ] } ), parse },
		{ name: 'point_cloud', input: drc( { attributes: [ position, color( 3, [ 0, 0.04, 0.05, 0.5, 1, 2, - 1, 0.25, 0.75 ] ) ] } ), parse },
		{ name: 'integers_not_normalized', input: drc( { attributes: [ { ...rgba, normalized: false }, position ] } ), parse },
		{ name: 'one_component_color', input: drc( { attributes: [ position, color( 1, [ 0.5, 0.6, 0.7 ] ) ] } ), parse },
		{ name: 'two_component_color', input: drc( { attributes: [ position, color( 2, [ 0.5, 0.6, 0.7, 0.8, 0.9, 1 ] ) ] } ), parse },
		{ name: 'first_of_a_semantic', input: drc( { attributes: [ uv, position, { ...uv, data: [ 1, 2, 3, 4, 5, 6 ] } ] } ), parse },
		{ name: 'generic_only', input: drc( { faces, attributes: [ { ...position, semantic: GENERIC } ] } ), parse },
		{ name: 'unexpected_type', input: drc( { faces, type: 2, attributes: [ position ] } ), parse },
		{ name: 'truncated', input: mesh.subarray( 0, mesh.length - 5 ), parse },
		{ name: 'not_draco', input: Buffer.from( 'not a draco file' ), parse },
		{ name: 'empty', input: '', parse },
	];

};
