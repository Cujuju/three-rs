// Writes `files/` and `oracle.json` for `tests/loaders_images.rs`: what
// three.js' own DDS, KTX, PVR, TGA, IES, EXR and TIFF loaders read from its
// example textures and from small files made here.
//
//     node tests/image_loaders/gen.mjs   # THREE_JS_DIR, or ~/src/vendor/three.js
//
// The loaders import from the bare specifier 'three', which node cannot
// resolve inside the checkout, so each is copied to a temp file with its
// imports made absolute. `files/*.tif` come from `make_tiff.py`, as libtiff
// writes them.
//
// Texels are recorded as an FNV-1a-32 over their little-endian bytes.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { exrFiles } from './exr_files.mjs';

const THREE = process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const FILES = fileURLToPath( new URL( 'files/', import.meta.url ) );
const EXAMPLES = path.join( THREE, 'examples' );
const build = pathToFileURL( path.join( THREE, 'build/three.module.js' ) ).href;
const libs = pathToFileURL( path.join( EXAMPLES, 'jsm/libs/' ) ).href;
const tmp = fs.mkdtempSync( path.join( os.tmpdir(), 'image-oracle-' ) );

// UTIF logs, and looks for a colour library on `window`.
globalThis.window = {};
const { log } = console;
console.log = console.warn = () => {};

async function loader( name ) {

	const patched = path.join( tmp, `${ name }.mjs` );
	fs.writeFileSync( patched, fs.readFileSync( path.join( EXAMPLES, `jsm/loaders/${ name }.js` ), 'utf8' )
		.replaceAll( 'from \'three\'', `from '${ build }'` )
		.replaceAll( 'from \'../libs/', `from '${ libs }` ) );
	return ( await import( pathToFileURL( patched ).href ) )[ name ];

}

const { FloatType, HalfFloatType, UnsignedByteType, RGBAFormat, RGFormat, RedFormat } = await import( build );

// Deterministic, so `files/` only changes when this does.
let state = 1;
function random() {

	state = Math.imul( state, 48271 ) >>> 0;
	return state / 2 ** 32;

}

function hash( data ) {

	// The bits of a NaN are the engine's choice.
	if ( data instanceof Float32Array ) {

		const quiet = new Uint32Array( data.buffer.slice( data.byteOffset, data.byteOffset + data.byteLength ) );
		data = quiet.map( ( word, i ) => Number.isNaN( data[ i ] ) ? 0x7fc00000 : word );

	} else if ( data instanceof Uint16Array ) {

		data = data.map( ( half ) => ( half & 0x7fff ) > 0x7c00 ? 0x7e00 : half );

	}

	const bytes = new Uint8Array( data.buffer, data.byteOffset, data.byteLength );
	let h = 0x811c9dc5;
	for ( let i = 0; i < bytes.length; i ++ ) h = Math.imul( h ^ bytes[ i ], 0x01000193 );
	return h >>> 0;

}

// --- files made here ---------------------------------------------------------

const noise = ( length ) => Buffer.from( Array.from( { length }, () => random() * 256 ) );
const words = ( ...values ) => Buffer.from( new Uint32Array( values ).buffer );
const made = {};

for ( const [ name, bytes ] of Object.entries( exrFiles( random ) ) ) made[ `${ name }.exr` ] = bytes;

function tga( type, bits, flags ) {

	const [ width, height ] = [ 7, 5 ];
	const indexed = type % 8 === 1;
	const header = Buffer.alloc( 18 );
	header[ 0 ] = 3; // an ID field to skip
	header[ 1 ] = indexed ? 1 : 0;
	header[ 2 ] = type;
	if ( indexed ) header.writeUInt16LE( 16, 5 ), header[ 7 ] = 24;
	header.writeUInt16LE( width, 12 );
	header.writeUInt16LE( height, 14 );
	header[ 16 ] = bits;
	header[ 17 ] = flags;
	const pixel = () => indexed ? Buffer.from( [ random() * 16 ] ) : noise( bits / 8 );
	const body = [];
	for ( let left = width * height; left > 0; ) {

		// Packets of up to nine, across the ends of rows.
		const count = type > 8 ? Math.min( left, Math.ceil( random() * 9 ) ) : left;
		const run = type > 8 && random() < 0.5;
		if ( type > 8 ) body.push( Buffer.from( [ count - 1 | ( run ? 128 : 0 ) ] ) );
		for ( let i = 0; i < ( run ? 1 : count ); i ++ ) body.push( pixel() );
		left -= count;

	}

	return Buffer.concat( [ header, noise( 3 ), indexed ? noise( 48 ) : Buffer.alloc( 0 ), ...body ] );

}

const TOP = 0x20, RIGHT = 0x10;
made[ 'indexed.tga' ] = tga( 1, 8, 0 );
made[ 'rgb16.tga' ] = tga( 2, 16, TOP );
made[ 'rgb24.tga' ] = tga( 2, 24, RIGHT );
made[ 'rgb32.tga' ] = tga( 2, 32, TOP | RIGHT | 8 );
made[ 'grey16.tga' ] = tga( 3, 16, 0 );
made[ 'rle_indexed.tga' ] = tga( 9, 8, TOP );
made[ 'rle_rgb16.tga' ] = tga( 10, 16, 0 );
made[ 'rle_rgb24.tga' ] = tga( 10, 24, TOP );
made[ 'rle_rgb32.tga' ] = tga( 10, 32, RIGHT );
made[ 'rle_grey8.tga' ] = tga( 11, 8, TOP | RIGHT );
made[ 'rle_grey16.tga' ] = tga( 11, 16, TOP );

function ies( { tilt = 'NONE', vertical, horizontal, separator = ' ' } ) {

	const candelas = horizontal.map( ( _, i ) => vertical.map( ( _, j ) => ( 1000 + 37 * i * j - 11 * j ).toFixed( 1 ) ).join( separator ) );
	return Buffer.from( [
		'IESNA:LM-63-2002', '[TEST] made for a test', `TILT=${ tilt }`,
		`1 1000 0.5 ${ vertical.length } ${ horizontal.length } 1 2 0.1 0.2 0`, '1.5 0.9 100',
		vertical.join( separator ), horizontal.join( ' ' ), ...candelas, ''
	].join( '\r\n' ) );

}

const range = ( end, step ) => Array.from( { length: end / step + 1 }, ( _, i ) => i * step );
made[ 'round.ies' ] = ies( { vertical: range( 90, 10 ), horizontal: [ 0 ] } );
made[ 'quarter.ies' ] = ies( { vertical: range( 180, 15 ), horizontal: range( 90, 22.5 ), separator: ', ' } );
made[ 'half_tilt.ies' ] = ies( { tilt: 'INCLUDE\r\n1\r\n3\r\n0 45 90\r\n1 0.9 0.8', vertical: range( 90, 30 ), horizontal: range( 180, 45 ) } );
made[ 'whole.ies' ] = ies( { vertical: range( 90, 30 ), horizontal: range( 360, 90 ) } );

function dds( fourCC, { cube = false, levels = 1 } ) {

	const header = new Uint32Array( 32 );
	const size = 16;
	header[ 0 ] = 0x20534444;
	header[ 1 ] = 124;
	header[ 2 ] = 0x20000;
	header[ 3 ] = header[ 4 ] = size;
	header[ 7 ] = levels;
	header[ 21 ] = Buffer.from( fourCC ).readUInt32LE();
	header[ 28 ] = cube ? 0xfe00 : 0;
	let bytes = 0;
	for ( let i = 0; i < levels; i ++ ) bytes += ( Math.max( 4, size >> i ) / 4 ) ** 2 * 8;
	return Buffer.concat( [ Buffer.from( header.buffer ), noise( bytes * ( cube ? 6 : 1 ) ) ] );

}

made[ 'cube_dxt1_mip.dds' ] = dds( 'DXT1', { cube: true, levels: 5 } );
made[ 'etc1.dds' ] = dds( 'ETC1', {} );

// Six faces of one level, with key-value data to skip.
made[ 'cube_bc1.ktx' ] = Buffer.concat( [
	Buffer.from( '\xABKTX 11\xBB\r\n\x1A\n', 'latin1' ),
	words( 0x04030201, 0, 1, 0, 0x83f0, 0x1907, 8, 8, 0, 0, 6, 1, 8 ), noise( 8 ), words( 32 ), noise( 32 * 6 )
] );

fs.mkdirSync( FILES, { recursive: true } );
for ( const [ name, bytes ] of Object.entries( made ) ) fs.writeFileSync( path.join( FILES, name ), bytes );

// --- what three.js reads -----------------------------------------------------

const vendor = ( directory, extension ) => fs.readdirSync( path.join( EXAMPLES, directory ) )
	.filter( ( name ) => name.endsWith( extension ) ).sort().map( ( name ) => `examples/${ directory }/${ name }` );
const local = ( extension ) => fs.readdirSync( FILES ).filter( ( name ) => name.endsWith( extension ) ).sort();

function read( file ) {

	const bytes = fs.readFileSync( file.startsWith( 'examples/' ) ? path.join( THREE, file ) : path.join( FILES, file ) );
	return new Uint8Array( bytes ).buffer;

}

const out = { note: 'generated by tests/image_loaders/gen.mjs; do not hand-edit' };

out.compressed = [];
for ( const extension of [ 'dds', 'ktx', 'pvr' ] ) {

	const Loader = await loader( `${ extension.toUpperCase() }Loader` );
	for ( const file of [ ...vendor( 'textures/compressed', extension ), ...local( extension ) ] ) {

		const { mipmaps, width, height, format, mipmapCount, isCubemap } = new Loader().parse( read( file ), true );
		out.compressed.push( {
			file, width, height, format, mipmapCount, isCubemap: isCubemap === true,
			mipmaps: mipmaps.map( ( m ) => [ m.width, m.height, m.data.length, hash( m.data ) ] ),
		} );

	}

}

const TGALoader = await loader( 'TGALoader' );
out.tga = [ 'examples/textures/crate_color8.tga', 'examples/textures/crate_grey8.tga', ...local( 'tga' ) ].map( ( file ) => {

	const { width, height, data } = new TGALoader().parse( read( file ) );
	return { file, width, height, hash: hash( data ) };

} );

const IESLoader = await loader( 'IESLoader' );
out.ies = [ ...vendor( 'ies', 'ies' ), ...local( 'ies' ) ].map( ( file ) => {

	const result = { file };
	for ( const [ name, type ] of Object.entries( { half: HalfFloatType, float: FloatType, byte: UnsignedByteType } ) ) {

		const loader = new IESLoader();
		loader.type = type;
		const { width, height, data } = loader.parse( Buffer.from( read( file ) ).toString() ).image;
		Object.assign( result, { width, height, [ name ]: hash( data ) } );

	}

	return result;

} );

const EXRLoader = await loader( 'EXRLoader' );
out.exr = [];
for ( const file of [ 'examples/textures/memorial.exr', 'examples/textures/piz_compressed.exr', ...local( 'exr' ) ] ) {

	const parts = file.startsWith( 'multipart' ) ? [ 0, 1, 9 ] : [ 0 ];
	const formats = /^(zip|zip_y|zip_yc|deep)\.exr$/.test( file ) ? [ RGBAFormat, RGFormat, RedFormat ] : [ RGBAFormat ];
	for ( const part of parts ) for ( const outputFormat of formats ) {

		const parse = ( type ) => new EXRLoader().setDataType( type ).setOutputFormat( outputFormat ).setPart( part ).parse( read( file ) );
		const { header, width, height, format, data } = parse( HalfFloatType );
		const attributes = Object.keys( header ).filter( ( name ) => ! [ 'version', 'spec', '_chunkOffsets' ].includes( name ) );
		out.exr.push( {
			file, part, outputFormat, width, height, format, attributes,
			half: hash( data ), float: hash( parse( FloatType ).data ), first: Array.from( data.slice( 0, 4 ) ),
		} );

	}

}

const TIFFLoader = await loader( 'TIFFLoader' );
const { default: UTIF } = await import( `${ libs }utif.module.js` );
out.tiff = [ ...vendor( 'textures/tiff', 'tif' ), ...local( 'tif' ).filter( ( file ) => ! file.startsWith( 'pillow_' ) ) ].map( ( file ) => {

	const { width, height, data } = new TIFFLoader().parse( read( file ) );
	if ( file === 'jpeg_grey.tif' ) {

		// UTIF decodes this to RGB, and then takes that for grey.
		const decoder = new UTIF.JpegDecoder();
		decoder.parse( new Uint8Array( read( 'grey.jpg' ) ) );
		const grey = decoder.getData( { width, height } );
		data.forEach( ( _, i ) => data[ i ] = i % 4 === 3 ? 255 : grey[ i >> 2 ] );

	}

	// UTIF works out the last alpha from a sample past the end.
	if ( file === 'cmyk.tif' ) data[ data.length - 1 ] = 255;
	return { file, width, height, hash: hash( data ), first: Array.from( data.slice( 0, 8 ) ) };

} );
// Files UTIF misreads, as `make_tiff.py` has Pillow read them.
out.tiff.push( ...JSON.parse( fs.readFileSync( path.join( FILES, 'pillow.json' ), 'utf8' ) ).map( ( { file, width, height, data } ) =>
	( { file, width, height, hash: hash( Buffer.from( data, 'hex' ) ), first: [ ...Buffer.from( data.slice( 0, 16 ), 'hex' ) ] } ) ) );

fs.writeFileSync( new URL( 'oracle.json', import.meta.url ), JSON.stringify( out, null, '\t' )
	.replace( /\[\s+([^[\]{}]*?)\s+\]/g, ( _, list ) => `[ ${ list.replace( /\s+/g, ' ' ) } ]` ) + '\n' );
fs.rmSync( tmp, { recursive: true, force: true } );
log( Object.entries( out ).slice( 1 ).map( ( [ name, cases ] ) => `${ name } ${ cases.length }` ).join( ', ' ) );
