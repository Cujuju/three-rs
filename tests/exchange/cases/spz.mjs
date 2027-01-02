import zlib from 'node:zlib';
import { geometry } from '../describe.mjs';

export const binary = true;

const MAGIC = 0x5053474e;
const SH_VECTORS = [ 0, 3, 8, 15, 24, 0 ];

function header( { magic = MAGIC, version, count, sh, fractionalBits = 12, flags = 0, streams = 0 } ) {

	const out = Buffer.alloc( 16 );
	out.writeUInt32LE( magic, 0 );
	out.writeUInt32LE( version, 4 );
	out.writeUInt32LE( count, 8 );
	out.set( [ sh, fractionalBits, flags, streams ], 12 );
	return out;

}

// Each attribute's bytes, from a counter.
function sections( { version, count, sh } ) {

	let seed = 7;
	const bytes = ( perSplat ) => Buffer.from( Array.from( { length: count * perSplat }, () => ( seed = ( seed * 48271 ) % 0x7fffffff ) & 255 ) );
	const all = [ version === 1 ? 6 : 9, 1, 3, 3, version >= 3 ? 4 : 3, SH_VECTORS[ sh ] * 3 ].map( bytes );
	// Finite halves: three logs a bounding sphere that is not.
	if ( version === 1 ) all[ 0 ].forEach( ( b, i, positions ) => positions[ i ] = i % 2 ? b & 0xbf : b );
	return all;

}

function gzipped( options ) {

	const o = { count: 5, sh: 0, extra: 0, ...options };
	return zlib.gzipSync( Buffer.concat( [ header( o ), ...sections( o ), Buffer.alloc( o.extra ) ] ) );

}

function v4( options ) {

	const o = { version: 4, count: 5, sh: 0, gap: 0, drop: 0, ...options };
	const streams = sections( o ).filter( ( s ) => s.length > 0 )
		.map( ( s ) => zlib.zstdCompressSync( o.resize ? Buffer.alloc( s.length + o.resize ) : s ) );
	const toc = Buffer.alloc( streams.length * 16 );
	streams.forEach( ( s, i ) => toc.writeBigUInt64LE( BigInt( s.length ), i * 16 ) );
	const tocOffset = Buffer.alloc( 4 + o.gap );
	tocOffset.writeUInt32LE( 20 + o.gap );
	return Buffer.concat( [ header( { ...o, streams: streams.length - o.drop } ), tocOffset, toc, ...streams ] );

}

export const cases = async ( { addon } ) => {

	const { SPZLoader } = await addon( 'loaders/SPZLoader.js' );
	const parse = async ( data ) => geometry( await new SPZLoader().parse( data ) );

	return [
		{ name: 'lion_v3', asset: 'models/spz/lion.v3.spz', parse },
		{ name: 'tomatoes_v4', asset: 'models/spz/tomatoes.v4.spz', parse },
		{ name: 'v1', input: gzipped( { version: 1 } ), parse },
		{ name: 'v2_sh_1', input: gzipped( { version: 2, sh: 1 } ), parse },
		{ name: 'v2_fractional_bits', input: gzipped( { version: 2, fractionalBits: 33 } ), parse },
		{ name: 'v2_negative_scale', input: gzipped( { version: 2, fractionalBits: 31 } ), parse },
		{ name: 'v3_sh_2', input: gzipped( { version: 3, sh: 2 } ), parse },
		{ name: 'v3_sh_3', input: gzipped( { version: 3, sh: 3 } ), parse },
		{ name: 'v3_sh_4', input: gzipped( { version: 3, sh: 4 } ), parse },
		{ name: 'v3_lod', input: gzipped( { version: 3, flags: 0x80, extra: 30 } ), parse },
		{ name: 'v3_no_splats', input: gzipped( { version: 3, count: 0 } ), parse },
		{ name: 'v4', input: v4( {} ), parse },
		{ name: 'v4_sh_4', input: v4( { sh: 4, gap: 12, flags: 2 } ), parse },
		{ name: 'v4_stream_missing', input: v4( { drop: 1 } ), parse },
		{ name: 'v4_streams_too_long', input: v4( { resize: 1 } ), parse },
		{ name: 'v4_streams_too_short', input: v4( { resize: - 1 } ), parse },
		{ name: 'v3_degree_5', input: gzipped( { version: 3, sh: 5 } ), parse },
		{ name: 'v3_wrong_length', input: gzipped( { version: 3, extra: 1 } ), parse },
		{ name: 'gzipped_v4', input: gzipped( { version: 4 } ), parse },
		{ name: 'raw_v3', input: header( { version: 3, count: 0, sh: 0 } ), parse },
		{ name: 'wrong_magic', input: gzipped( { version: 3, magic: 1 } ), parse },
		{ name: 'short_header', input: zlib.gzipSync( Buffer.alloc( 15 ) ), parse },
		{ name: 'empty', input: '', parse },
	];

};
