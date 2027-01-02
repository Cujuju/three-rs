// Regenerates `oracle.json` from three.js' own `EXRLoader.parse`, so
// `tests/exr_loader.rs` grades the Rust decoder against the JavaScript one.
//
//     node tests/exr/gen.mjs            # THREE_JS_DIR, or ~/src/vendor/three.js
//
// Three kinds of case. `matcap` is the vendor's `040full.exr` (ZIP, half), read
// from the three.js tree and hashed. `made` are small files this script
// writes, carried in the oracle as hex, for the layouts no vendor file
// has: the other codecs, FLOAT channels, tiles, luminance and chroma. What
// they decode to is still three's answer, not this script's. `files` are the
// vendor's `memorial.exr` and `piz_compressed.exr` and what `files.mjs` writes
// to `files/`, for the other compressions, deep data and several parts.
//
// `EXRLoader.js` imports the bare specifier 'three' and a relative fflate, so
// it is copied to a temp file with those imports made absolute.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { exrFiles } from './files.mjs';

const THREE = process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const build = pathToFileURL( path.join( THREE, 'build/three.module.js' ) ).href;
const jsm = pathToFileURL( path.join( THREE, 'examples/jsm/' ) ).href;

const tmp = fs.mkdtempSync( path.join( os.tmpdir(), 'exr-oracle-' ) );
const patched = path.join( tmp, 'EXRLoader.mjs' );
fs.writeFileSync( patched, fs.readFileSync( path.join( THREE, 'examples/jsm/loaders/EXRLoader.js' ), 'utf8' )
	.replace( "from 'three'", `from '${ build }'` )
	.replaceAll( "from '../", `from '${ jsm }` ) );

const { EXRLoader } = await import( pathToFileURL( patched ).href );
const { DataUtils, FloatType, HalfFloatType, RGBAFormat, RGFormat, RedFormat, REVISION } = await import( build );

const arrayBuffer = b => b.buffer.slice( b.byteOffset, b.byteOffset + b.byteLength );

// FNV-1a 64 over the little-endian bytes.
function fnv1a64( array ) {

	let h = 0xcbf29ce484222325n;
	for ( const byte of new Uint8Array( array.buffer, array.byteOffset, array.byteLength ) ) {

		h = ( ( h ^ BigInt( byte ) ) * 0x100000001b3n ) & 0xffffffffffffffffn;

	}

	return h.toString( 16 ).padStart( 16, '0' );

}

// --- a small EXR writer

const NONE = 0, RLE = 1, ZIPS = 2, ZIP = 3;
const HALF = 1, FLOAT = 2;

const i32 = v => { const b = Buffer.alloc( 4 ); b.writeInt32LE( v ); return b; };
const cstr = s => Buffer.from( s + '\0' );
const attribute = ( name, type, value ) => Buffer.concat( [ cstr( name ), cstr( type ), i32( value.length ), value ] );

function shuffle( raw ) {

	const half = Math.ceil( raw.length / 2 );
	const out = Buffer.alloc( raw.length );
	raw.forEach( ( byte, i ) => out[ ( i & 1 ? half : 0 ) + ( i >> 1 ) ] = byte );
	for ( let i = out.length - 1; i > 0; i -- ) out[ i ] = ( out[ i ] - out[ i - 1 ] + 128 ) & 255;
	return out;

}

function runLength( raw ) {

	const out = [];
	for ( let i = 0; i < raw.length; ) {

		let run = 1;
		while ( run < 128 && raw[ i + run ] === raw[ i ] ) run ++;
		if ( run >= 3 ) {

			out.push( run - 1, raw[ i ] );
			i += run;

		} else {

			let n = 1;
			while ( n < 127 && i + n < raw.length && ! ( raw[ i + n ] === raw[ i + n + 1 ] && raw[ i + n ] === raw[ i + n + 2 ] ) ) n ++;
			out.push( 256 - n, ...raw.subarray( i, i + n ) );
			i += n;

		}

	}

	return Buffer.from( out );

}

function compress( raw, compression ) {

	const packed = compression === RLE ? runLength( shuffle( raw ) )
		: compression === NONE ? raw : zlib.deflateSync( shuffle( raw ) );
	return packed.length < raw.length ? packed : raw;

}

// `value( channel, x, y )` for a data window whose origin is not zero.
function write( { width, height, channels, type = HALF, compression = NONE, tiles, mipmap, decreasing, value } ) {

	const xMin = 3, yMin = - 2;
	const box = Buffer.concat( [ xMin, yMin, xMin + width - 1, yMin + height - 1 ].map( i32 ) );
	const list = Buffer.concat( [ ...channels.map( c => Buffer.concat( [ cstr( c ), i32( type ), i32( 0 ), i32( 1 ), i32( 1 ) ] ) ), Buffer.alloc( 1 ) ] );
	const head = [
		i32( 20000630 ), Buffer.from( [ 2, tiles ? 2 : 0, 0, 0 ] ),
		attribute( 'channels', 'chlist', list ),
		attribute( 'comments', 'string', Buffer.from( 'made by gen.mjs' ) ),
		attribute( 'compression', 'compression', Buffer.from( [ compression ] ) ),
		attribute( 'dataWindow', 'box2i', box ),
		attribute( 'displayWindow', 'box2i', box ),
		attribute( 'lineOrder', 'lineOrder', Buffer.from( [ decreasing ? 1 : 0 ] ) ),
	];
	if ( tiles ) head.push( attribute( 'tiles', 'tiledesc', Buffer.concat( [ i32( tiles[ 0 ] ), i32( tiles[ 1 ] ), Buffer.from( [ mipmap ? 1 : 0 ] ) ] ) ) );
	head.push( Buffer.alloc( 1 ) );

	const pixels = ( x0, y0, columns, lines ) => {

		const out = [];
		for ( let y = y0; y < y0 + lines; y ++ ) for ( const c of channels ) for ( let x = x0; x < x0 + columns; x ++ ) {

			const b = Buffer.alloc( type * 2 );
			if ( type === HALF ) b.writeUInt16LE( DataUtils.toHalfFloat( value( c, x, y ) ) );
			else b.writeFloatLE( value( c, x, y ) );
			out.push( b );

		}

		return Buffer.concat( out );

	};

	const chunks = [];
	if ( tiles ) {

		// The lower levels' pixels are the top level's corner: nothing reads them.
		const levels = mipmap ? Math.floor( Math.log2( Math.max( width, height ) ) ) + 1 : 1;
		for ( let l = 0; l < levels; l ++ ) {

			const w = Math.max( width >> l, 1 ), h = Math.max( height >> l, 1 );
			for ( let y = 0; y < h; y += tiles[ 1 ] ) for ( let x = 0; x < w; x += tiles[ 0 ] ) {

				const data = compress( pixels( x, y, Math.min( tiles[ 0 ], w - x ), Math.min( tiles[ 1 ], h - y ) ), compression );
				chunks.push( Buffer.concat( [ i32( x / tiles[ 0 ] ), i32( y / tiles[ 1 ] ), i32( l ), i32( l ), i32( data.length ), data ] ) );

			}

		}

	} else {

		const block = compression === ZIP ? 16 : 1;
		for ( let y = 0; y < height; y += block ) {

			const data = compress( pixels( 0, y, width, Math.min( block, height - y ) ), compression );
			chunks.push( Buffer.concat( [ i32( y + yMin ), i32( data.length ), data ] ) );

		}

		if ( decreasing ) chunks.reverse();

	}

	const header = Buffer.concat( head );
	const table = Buffer.alloc( chunks.length * 8 );
	let at = header.length + table.length;
	chunks.forEach( ( chunk, i ) => { table.writeBigInt64LE( BigInt( at ), i * 8 ); at += chunk.length; } );
	return Buffer.concat( [ header, table, ...chunks ] );

}

// --- the cases

const RGB = [ 'B', 'G', 'R' ], RGBA = [ 'A', ...RGB ];
// Smooth enough to compress, a value per channel, negative and above one.
const ramp = ( c, x, y ) => ( ( x >> 2 ) - 1 ) * 0.25 + y * 0.125 + 'ABGRYZ'.indexOf( c[ 0 ] ) * 3;
const chroma = ( c, x, y ) => c === 'Y' ? 0.25 + x * 0.1 : ( c === 'RY' ? 0.3 : - 0.2 ) * ( y - 1 );
const size = { width: 21, height: 19 };

const made = {
	none_half: { ...size, channels: RGBA, value: ramp },
	none_float: { ...size, channels: RGB, type: FLOAT, value: ( c, x, y ) => ramp( c, x, y ) / 3 },
	rle_half: { ...size, channels: RGBA, compression: RLE, value: ramp },
	zips_float: { ...size, channels: RGBA, type: FLOAT, compression: ZIPS, value: ramp },
	zip_decreasing: { ...size, channels: RGB, compression: ZIP, decreasing: true, value: ramp },
	// `Z` is a channel the decoder steps over.
	zip_extra_channel: { ...size, channels: [ ...RGBA, 'Z' ], compression: ZIP, value: ramp },
	tiles_zip: { ...size, channels: RGBA, compression: ZIP, tiles: [ 8, 6 ], value: ramp },
	tiles_mipmap: { ...size, channels: RGB, compression: RLE, tiles: [ 8, 8 ], mipmap: true, value: ramp },
	luminance: { ...size, channels: [ 'Y' ], compression: ZIPS, value: ramp },
	chroma: { width: 7, height: 5, channels: [ 'BY', 'RY', 'Y' ], value: chroma },
};

const out = { note: `generated by gen.mjs over three.js r${ REVISION } EXRLoader.parse; do not hand-edit` };

{

	const u16 = new EXRLoader().parse( arrayBuffer( fs.readFileSync( path.join( THREE, 'examples/textures/matcaps/040full.exr' ) ) ) );
	const f32 = new EXRLoader().setDataType( FloatType ).parse( arrayBuffer( fs.readFileSync( path.join( THREE, 'examples/textures/matcaps/040full.exr' ) ) ) );
	const { width, height, flipY, data } = u16;
	out.matcap = {
		width, height, flipY,
		half: fnv1a64( data ),
		float: fnv1a64( f32.data ),
		// Fixed texels, so a failure says where.
		probes: [ 0, 1, 511, 512, 100000, 131328, 200001, 262143 ].map( texel => ( { texel, rgba: Array.from( data.slice( texel * 4, texel * 4 + 4 ) ) } ) ),
	};

}

out.made = Object.entries( made ).map( ( [ name, options ] ) => {

	const file = write( options );
	const parse = type => new EXRLoader().setDataType( type ).parse( arrayBuffer( file ) );
	const half = parse( HalfFloatType ), float = parse( FloatType );
	return {
		name, file: file.toString( 'hex' ),
		width: half.width, height: half.height,
		half: fnv1a64( half.data ), float: fnv1a64( float.data ),
		first: Array.from( half.data.slice( 0, 4 ) ), last: Array.from( half.data.slice( - 4 ) ),
	};

} );

// Deterministic, so `files/` only changes when `files.mjs` does.
let state = 1;
const random = () => ( state = Math.imul( state, 48271 ) >>> 0 ) / 2 ** 32;

// The bits of a NaN are the engine's choice, so each counts as the same one.
function quiet( data ) {

	if ( data instanceof Uint16Array ) return data.map( ( half ) => ( half & 0x7fff ) > 0x7c00 ? 0x7e00 : half );
	const words = new Uint32Array( data.slice().buffer );
	return words.map( ( word, i ) => Number.isNaN( data[ i ] ) ? 0x7fc00000 : word );

}

const files = fileURLToPath( new URL( 'files/', import.meta.url ) );
fs.mkdirSync( files, { recursive: true } );
const names = Object.entries( exrFiles( random ) ).map( ( [ name, bytes ] ) => {

	fs.writeFileSync( path.join( files, `${ name }.exr` ), bytes );
	return `${ name }.exr`;

} );
const formats = { Rgba: RGBAFormat, Rg: RGFormat, Red: RedFormat };
out.files = [ 'examples/textures/memorial.exr', 'examples/textures/piz_compressed.exr', ...names ].flatMap( file => {

	const bytes = fs.readFileSync( file.startsWith( 'examples/' ) ? path.join( THREE, file ) : path.join( files, file ) );
	// 9 is past the end, which is the last part.
	const parts = file.startsWith( 'multipart' ) ? [ 0, 1, 9 ] : [ 0 ];
	const asked = /^(zip|zip_y|zip_yc|deep)\.exr$/.test( file ) ? Object.keys( formats ) : [ 'Rgba' ];
	return parts.flatMap( part => asked.map( outputFormat => {

		const parse = type => new EXRLoader().setDataType( type ).setOutputFormat( formats[ outputFormat ] ).setPart( part ).parse( arrayBuffer( bytes ) );
		const { header, width, height, format, data } = parse( HalfFloatType );
		return {
			file, part, outputFormat, width, height,
			format: Object.keys( formats ).find( name => formats[ name ] === format ),
			attributes: Object.keys( header ).filter( name => ! [ 'version', 'spec', '_chunkOffsets' ].includes( name ) ),
			first: Array.from( data.slice( 0, 4 ) ),
			half: fnv1a64( quiet( data ) ), float: fnv1a64( quiet( parse( FloatType ).data ) ),
		};

	} ) );

} );

fs.writeFileSync( new URL( 'oracle.json', import.meta.url ), JSON.stringify( out, null, '\t' ) + '\n' );
console.log( out.matcap, out.made.map( ( { file, ...rest } ) => [ rest.name, file.length, rest.first.join() ].join( ' ' ) ) );
