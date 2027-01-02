// Small OpenEXR files for `gen.mjs` to write to `files/`: the lossy and packed
// compressions, deep data, several parts, and the channel sets that go with
// them. Lossy blocks need no encoder, as any bytes of the right length decode.

import zlib from 'node:zlib';

const HALF = 1, FLOAT = 2;
const NONE = 0, RLE = 1, ZIPS = 2, ZIP = 3, PXR24 = 5, B44 = 6, B44A = 7, DWAA = 8, DWAB = 9;
const LINES = { [ NONE ]: 1, [ RLE ]: 1, [ ZIPS ]: 1, [ ZIP ]: 16, [ PXR24 ]: 16, [ B44 ]: 32, [ B44A ]: 32, [ DWAA ]: 32, [ DWAB ]: 256 };

const int32 = ( ...values ) => Buffer.from( new Int32Array( values ).buffer );
const float32 = ( ...values ) => Buffer.from( new Float32Array( values ).buffer );
const uint64 = ( ...values ) => Buffer.from( new BigUint64Array( values.map( BigInt ) ).buffer );
const uint16 = ( values ) => Buffer.from( new Uint16Array( values ).buffer );
const string = ( text ) => Buffer.from( text + '\0', 'latin1' );
const attribute = ( name, type, value ) => Buffer.concat( [ string( name ), string( type ), int32( value.length ), value ] );

// --- codecs ------------------------------------------------------------------

// Splits even from odd bytes and stores differences.
function predict( raw ) {

	const split = Buffer.concat( [ raw.filter( ( _, i ) => i % 2 === 0 ), raw.filter( ( _, i ) => i % 2 === 1 ) ] );
	return Buffer.from( split.map( ( byte, i ) => i === 0 ? byte : byte - split[ i - 1 ] + 128 ) );

}

function runs( bytes ) {

	const out = [];
	for ( let i = 0; i < bytes.length; ) {

		const repeats = ( at ) => at + 2 < bytes.length && bytes[ at ] === bytes[ at + 1 ] && bytes[ at ] === bytes[ at + 2 ];
		let n = 1;
		if ( repeats( i ) ) {

			while ( n < 128 && bytes[ i + n ] === bytes[ i ] ) n ++;
			out.push( n - 1, bytes[ i ] );

		} else {

			while ( n < 127 && i + n < bytes.length && ! repeats( i + n ) ) n ++;
			out.push( 256 - n, ...bytes.subarray( i, i + n ) );

		}

		i += n;

	}

	return Buffer.from( out );

}

// Half and float planes, high bytes first, as differences along the row.
function pxr24( rows, channels ) {

	const out = [];
	for ( const row of rows ) channels.forEach( ( channel, c ) => {

		const words = channel.type === HALF
			? new Uint16Array( new Uint8Array( row[ c ] ).buffer )
			: new Uint32Array( new Uint8Array( row[ c ] ).buffer ).map( ( word ) => word & 0xffffff00 );
		const shifts = channel.type === HALF ? [ 8, 0 ] : [ 24, 16, 8 ];
		const differences = Array.from( words, ( word, i ) => i === 0 ? word : word - words[ i - 1 ] );
		for ( const shift of shifts ) out.push( Buffer.from( differences.map( ( d ) => d >>> shift ) ) );

	} );
	return zlib.deflateSync( Buffer.concat( out ) );

}

function b44( channels, width, lines, flat, random ) {

	const out = [];
	for ( const channel of channels ) {

		const blocks = Math.ceil( Math.ceil( width / channel.x ) / 4 ) * Math.ceil( Math.ceil( lines / channel.y ) / 4 );
		for ( let i = 0; i < blocks; i ++ ) {

			const block = Buffer.from( Array.from( { length: 14 }, () => random() * 256 ) );
			block[ 0 ] = 0x80 + random() * 0x40; // positive
			block[ 2 ] = random() * 52;
			if ( flat && random() < 0.5 ) out.push( Buffer.from( [ block[ 0 ], block[ 1 ], 0xfc ] ) );
			else out.push( block );

		}

	}

	return Buffer.concat( out );

}

// The Huffman coding PIZ and DWA share, with codes of one length.
function huffman( values ) {

	const symbols = [ ...new Set( values ) ].sort( ( a, b ) => a - b );
	const first = symbols[ 0 ], run = symbols.at( - 1 ) + 1;
	symbols.push( run );
	const length = Math.max( 1, Math.ceil( Math.log2( symbols.length ) ) );

	let bits = [];
	const put = ( value, count ) => {

		for ( let i = count - 1; i >= 0; i -- ) bits.push( value >> i & 1 );

	};
	const flush = () => {

		const bytes = Buffer.alloc( Math.ceil( bits.length / 8 ) );
		bits.forEach( ( bit, i ) => bytes[ i >> 3 ] |= bit << ( 7 - i % 8 ) );
		bits = [];
		return bytes;

	};

	for ( let symbol = first, i = 0; symbol <= run; ) {

		const zeros = Math.min( symbols[ i ] - symbol, 255 + 6 );
		if ( zeros >= 6 ) put( 63, 6 ), put( zeros - 6, 8 ), symbol += zeros;
		else if ( zeros >= 2 ) put( 59 + zeros - 2, 6 ), symbol += zeros;
		else if ( zeros === 1 ) put( 0, 6 ), symbol ++;
		else put( length, 6 ), symbol ++, i ++;

	}

	const table = flush();
	for ( let i = 0; i < values.length; ) {

		put( symbols.indexOf( values[ i ] ), length );
		let n = 1;
		while ( n < 256 && values[ i + n ] === values[ i ] ) n ++;
		if ( n > 3 ) put( symbols.length - 1, length ), put( n - 1, 8 ), i += n;
		else i ++;

	}

	const count = bits.length;
	return Buffer.concat( [ int32( first, run, table.length, count, 0 ), table, flush() ] );

}

function dwa( channels, width, lines, deflateAc, random ) {

	const blocks = Math.ceil( width / 8 ) * Math.ceil( lines / 8 );
	const lossy = channels.filter( ( channel ) => channel.name !== 'A' );
	const ac = [];
	for ( let i = 0; i < blocks * lossy.length; i ++ ) {

		// Nothing, a few low frequencies, a run between two, or all 63.
		const kind = i % 4;
		const value = () => Math.floor( random() * 8 ) << 7 | 0x3400 | ( random() < 0.5 ? 0x8000 : 0 );
		if ( kind === 1 ) ac.push( value(), value(), value() );
		if ( kind === 2 ) ac.push( value(), 0xff00 | 20, value() );
		if ( kind === 3 ) for ( let k = 0; k < 63; k ++ ) ac.push( k % 9 ? 0 : value() );
		else ac.push( 0xff00 );

	}

	// Upstream takes the count of coefficients as the deflated size.
	let acData = deflateAc ? zlib.deflateSync( uint16( ac ), { level: 9 } ) : huffman( ac );
	if ( deflateAc ) {

		if ( acData.length > ac.length ) throw new Error( 'DWA test coefficients must deflate to half' );
		acData = Buffer.concat( [ acData, Buffer.alloc( ac.length - acData.length ) ] );

	}

	const dc = Array.from( { length: blocks * lossy.length }, () => 0x3800 + random() * 0x800 );
	const dcData = zlib.deflateSync( predict( uint16( dc ) ) );
	let rleData = Buffer.alloc( 0 ), rleRaw = 0, rleSize = 0;
	if ( lossy.length < channels.length ) {

		const plane = Array.from( { length: width * lines }, ( _, i ) => i % 7 ? 0x3c00 : 0x3800 + i % 256 );
		const raw = Buffer.from( [ ...plane.map( ( v ) => v & 255 ), ...plane.map( ( v ) => v >> 8 ) ] );
		const packed = runs( raw );
		rleRaw = raw.length;
		rleSize = packed.length;
		rleData = zlib.deflateSync( packed );

	}

	const colours = [ 'R', 'G', 'B' ];
	const rules = Buffer.concat( channels.map( ( { name } ) => {

		const kind = name === 'A' ? 2 << 2 : ( colours.indexOf( name ) + 1 ) << 4 | 1 << 2;
		return Buffer.concat( [ string( name ), Buffer.from( [ kind, HALF ] ) ] );

	} ) );
	return Buffer.concat( [
		uint64( 2, 0, 0, acData.length, dcData.length, rleData.length, rleSize, rleRaw, ac.length, dc.length, deflateAc ? 1 : 0 ),
		uint16( [ rules.length + 2 ] ), rules, acData, dcData, rleData
	] );

}

// --- files -------------------------------------------------------------------

function header( part, chunkCount ) {

	const { channels, compression, width, height, left = 0, top = 0 } = part;
	const box = int32( left, top, left + width - 1, top + height - 1 );
	const list = channels.map( ( c ) => Buffer.concat( [ string( c.name ), int32( c.type ), Buffer.from( [ c.linear ? 1 : 0, 0, 0, 0 ] ), int32( c.x, c.y ) ] ) );
	const attributes = [
		attribute( 'channels', 'chlist', Buffer.concat( [ ...list, Buffer.alloc( 1 ) ] ) ),
		attribute( 'compression', 'compression', Buffer.from( [ compression ] ) ),
		attribute( 'dataWindow', 'box2i', box ),
		attribute( 'displayWindow', 'box2i', box ),
		attribute( 'lineOrder', 'lineOrder', Buffer.from( [ part.decreasing ? 1 : 0 ] ) ),
		attribute( 'pixelAspectRatio', 'float', float32( 1 ) ),
		attribute( 'screenWindowCenter', 'v2f', float32( 0, 0 ) ),
		attribute( 'screenWindowWidth', 'float', float32( 1 ) ),
	];
	if ( part.tiles ) attributes.push( attribute( 'tiles', 'tiledesc', Buffer.concat( [ int32( ...part.tiles ), Buffer.from( [ part.levels ? 1 : 0 ] ) ] ) ) );
	if ( part.name ) attributes.push( attribute( 'name', 'string', Buffer.from( part.name ) ) );
	if ( part.name || part.deep ) {

		attributes.push( attribute( 'type', 'string', Buffer.from( part.deep ? 'deepscanline' : 'scanlineimage' ) ) );
		attributes.push( attribute( 'chunkCount', 'int', int32( chunkCount ) ) );

	}

	return Buffer.concat( [ ...attributes, Buffer.alloc( 1 ) ] );

}

// Smooth values with some noise in the low bits, so they compress; without the
// noise, and the same `repeat` times over, for RLE.
function samples( type, count, seed, random, repeat = 1 ) {

	const wave = Array.from( { length: count }, ( _, i ) => 1 + Math.sin( ( Math.floor( i / repeat ) * repeat + seed * 7 ) / 9 ) * 0.9 );
	if ( type === FLOAT ) return float32( ...wave.map( ( v ) => Math.round( v * 64 ) / 64 ) );
	return uint16( wave.map( ( v ) => 0x3000 + v * 0x700 & ~ 15 | ( repeat > 1 ? 0 : random() * 2 ) ) );

}

function encode( part, columns, lines, seed, random ) {

	const { channels, compression } = part;
	if ( compression === B44 || compression === B44A ) return b44( channels, columns, lines, compression === B44A, random );
	if ( compression === DWAA || compression === DWAB ) return dwa( channels, columns, lines, part.deflateAc, random );
	const rows = Array.from( { length: lines }, ( _, y ) => channels.map( ( c, i ) => part.noise
		? Buffer.from( Array.from( { length: columns * 2 * c.type }, ( _, i ) => i % 2 ? 0x30 + random() * 12 : random() * 256 ) )
		: samples( c.type, columns, seed + y + i * 5, random ) ) );
	const raw = Buffer.concat( rows.flat() );
	let packed = raw;
	if ( compression === RLE ) packed = runs( predict( raw ) );
	if ( compression === ZIP || compression === ZIPS ) packed = zlib.deflateSync( predict( raw ) );
	if ( compression === PXR24 ) packed = pxr24( rows, channels );
	return packed.length < raw.length ? packed : raw;

}

// Chunks of a part, without the part number.
function chunks( part, random ) {

	const { width, height, compression, top = 0 } = part;
	const out = [];
	if ( part.deep ) {

		const pack = ( raw ) => compression === RLE ? runs( predict( raw ) ) : compression === ZIPS ? zlib.deflateSync( predict( raw ) ) : raw;
		for ( let y = 0; y < height; y ++ ) {

			let total = 0;
			const counts = int32( ...Array.from( { length: width }, ( _, x ) => total += y === 2 ? 0 : ( x + y ) % 4 ) );
			const pixels = Buffer.concat( part.channels.map( ( c, i ) => samples( c.type, total, y + i, random, 8 ) ) );
			const [ table, data ] = [ pack( counts ), pack( pixels ) ];
			if ( compression !== NONE && ( table.length >= counts.length || total && data.length >= pixels.length ) ) throw new Error( `deep test data must compress: ${ [ y, compression, total, table.length, counts.length, data.length, pixels.length ] }` );
			out.push( Buffer.concat( [ int32( top + y ), uint64( table.length, data.length, pixels.length ), table, data ] ) );

		}

	} else if ( part.tiles ) {

		const [ xSize, ySize ] = part.tiles;
		for ( let level = 0, w = width, h = height; level === 0 || part.levels && ( w || h ); level ++, w >>= 1, h >>= 1 ) {

			const [ lw, lh ] = [ Math.max( w, 1 ), Math.max( h, 1 ) ];
			for ( let y = 0; y * ySize < lh; y ++ ) for ( let x = 0; x * xSize < lw; x ++ ) {

				const data = encode( part, Math.min( xSize, lw - x * xSize ), Math.min( ySize, lh - y * ySize ), x + y * 3, random );
				out.push( Buffer.concat( [ int32( x, y, level, level, data.length ), data ] ) );

			}

		}

	} else {

		const step = LINES[ compression ];
		for ( let y = 0; y < height; y += step ) {

			const data = encode( part, width, Math.min( step, height - y ), y, random );
			out.push( Buffer.concat( [ int32( top + y, data.length ), data ] ) );

		}

		if ( part.decreasing ) out.reverse();

	}

	return out;

}

function file( parts, random ) {

	const multiPart = parts.length > 1;
	const bodies = parts.map( ( part, index ) => chunks( part, random ).map( ( chunk ) => multiPart ? Buffer.concat( [ int32( index ), chunk ] ) : chunk ) );
	const flags = ( parts[ 0 ].tiles ? 2 : 0 ) | ( parts[ 0 ].deep ? 8 : 0 ) | ( multiPart ? 16 : 0 );
	const headers = Buffer.concat( [
		int32( 20000630 ), Buffer.from( [ 2, flags, 0, 0 ] ),
		...parts.map( ( part, i ) => header( part, bodies[ i ].length ) ),
		Buffer.alloc( multiPart ? 1 : 0 )
	] );
	let at = headers.length + bodies.flat().length * 8;
	const offsets = bodies.flat().map( ( chunk ) => ( at += chunk.length ) - chunk.length );
	return Buffer.concat( [ headers, uint64( ...offsets ), ...bodies.flat() ] );

}

const channel = ( name, type = HALF, x = 1, y = 1, linear = false ) => ( { name, type, x, y, linear } );
const rgb = ( type ) => [ channel( 'B', type ), channel( 'G', type ), channel( 'R', type ) ];
const rgba = ( type ) => [ channel( 'A', type ), ...rgb( type ) ];

/** The files, by name. */
export function exrFiles( random ) {

	const size = { width: 37, height: 41 };
	const parts = {
		none: { ...size, channels: rgb(), compression: NONE, left: - 3, top: 5 },
		rle: { ...size, channels: rgba(), compression: RLE },
		zips_float: { ...size, channels: rgb( FLOAT ), compression: ZIPS, decreasing: true },
		zip: { ...size, channels: rgba(), compression: ZIP },
		zip_stored: { width: 9, height: 20, channels: rgb(), compression: ZIP, noise: true },
		zip_y: { ...size, channels: [ channel( 'Y', FLOAT ) ], compression: ZIP },
		zip_yc: { ...size, channels: [ channel( 'BY' ), channel( 'RY' ), channel( 'Y' ) ], compression: ZIP },
		pxr24: { ...size, channels: rgba(), compression: PXR24 },
		pxr24_float: { ...size, channels: rgb( FLOAT ), compression: PXR24 },
		b44: { ...size, channels: [ channel( 'B' ), channel( 'G', HALF, 1, 1, true ), channel( 'R' ) ], compression: B44 },
		b44a: { ...size, channels: rgba(), compression: B44A },
		b44a_yc: { ...size, channels: [ channel( 'BY', HALF, 2, 2 ), channel( 'RY', HALF, 2, 2 ), channel( 'Y' ) ], compression: B44A },
		dwaa: { ...size, channels: rgba(), compression: DWAA },
		dwaa_deflate: { ...size, channels: rgb(), compression: DWAA, deflateAc: true },
		dwab_y: { ...size, channels: [ channel( 'Y' ) ], compression: DWAB },
		tiles: { ...size, channels: rgba(), compression: ZIP, tiles: [ 16, 12 ] },
		tiles_mipmap: { ...size, channels: rgb( FLOAT ), compression: RLE, tiles: [ 16, 16 ], levels: true },
		deep: { ...size, channels: [ ...rgba(), channel( 'Z', FLOAT ) ], compression: ZIPS, deep: true },
		deep_rle: { ...size, channels: rgba(), compression: RLE, deep: true, top: - 4 },
		deep_none: { width: 9, height: 7, channels: rgba( FLOAT ), compression: NONE, deep: true },
	};
	const files = Object.fromEntries( Object.entries( parts ).map( ( [ name, part ] ) => [ name, file( [ part ], random ) ] ) );
	files.multipart = file( [
		{ ...size, channels: rgba(), compression: ZIP, name: 'left' },
		{ width: 11, height: 18, channels: rgb( FLOAT ), compression: RLE, name: 'right' },
	], random );
	files.multipart_deep = file( [
		{ ...size, channels: rgba(), compression: ZIPS, deep: true, name: 'near' },
		{ ...size, channels: rgb(), compression: ZIPS, deep: true, name: 'far' },
	], random );
	return files;

}
