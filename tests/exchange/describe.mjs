// What `gen.mjs` records of three.js' objects, shared by every format.
//
// Arrays are recorded as a count, an FNV-1a-64 over their little-endian bytes
// and their first values as bit patterns; numbers that are not finite as
// strings. Every NaN is written as the canonical one, since its sign and
// payload depend on the CPU.

const HEAD = 6;
const WORDS = new Map( [ [ Float32Array, Uint32Array ], [ Float64Array, BigUint64Array ] ] );
const CANONICAL_NAN = new Map( [ [ Float32Array, 0x7fc00000 ], [ Float64Array, 0x7ff8000000000000n ] ] );

function fnv1a64( bytes ) {

	// Two 32-bit halves: BigInt is too slow for the megabytes of a volume.
	let hi = 0xcbf29ce4, lo = 0x84222325;
	for ( let i = 0; i < bytes.length; i ++ ) {

		lo = ( lo ^ bytes[ i ] ) >>> 0;
		// h * 0x100000001b3, modulo 2^64
		const low = lo * 0x1b3;
		hi = ( Math.imul( hi, 0x1b3 ) + ( lo << 8 ) + Math.floor( low / 0x100000000 ) ) >>> 0;
		lo = low >>> 0;

	}

	return hi.toString( 16 ).padStart( 8, '0' ) + lo.toString( 16 ).padStart( 8, '0' );

}

export function array( source ) {

	const copy = source.slice();
	const Words = WORDS.get( copy.constructor );
	let words = copy;
	if ( Words ) {

		words = new Words( copy.buffer );
		for ( let i = 0; i < copy.length; i ++ ) if ( Number.isNaN( copy[ i ] ) ) words[ i ] = CANONICAL_NAN.get( copy.constructor );

	}

	return {
		count: copy.length,
		hash: fnv1a64( new Uint8Array( copy.buffer, copy.byteOffset, copy.byteLength ) ),
		head: Array.from( words.subarray( 0, HEAD ), String ),
	};

}

export const f32 = ( values ) => array( Float32Array.from( values ) );

export const number = ( v ) => v === undefined ? 'NaN' : Number.isFinite( v ) ? v : String( v );
export const numbers = ( values ) => Array.from( values, number );

export const attribute = ( a ) => ( { type: a.array.constructor.name, itemSize: a.itemSize, normalized: a.normalized, array: array( a.array ) } );

export function geometry( g ) {

	const each = ( attributes, f ) => Object.fromEntries( Object.entries( attributes ).map( ( [ k, v ] ) => [ k, f( v ) ] ) );
	return {
		attributes: each( g.attributes, attribute ),
		index: g.index && array( Uint32Array.from( g.index.array ) ),
		// Rust groups store unsigned draw ranges. Missing COLLADA polygon counts can yield NaN.
		groups: g.groups.map( ( { start, count, materialIndex } ) => [
			Number.isNaN( start ) ? 0 : start, Number.isNaN( count ) ? 0 : count, materialIndex,
		] ),
		morphAttributes: each( g.morphAttributes, ( list ) => list.map( attribute ) ),
	};

}

function material( m ) {

	return { name: m.name ?? '', color: m.color.getHex(), vertexColors: m.vertexColors };

}

export function object( o ) {

	const out = {
		type: o.type,
		name: o.name ?? '',
		position: numbers( o.position ),
		quaternion: numbers( o.quaternion ),
		scale: numbers( o.scale ),
		children: o.children.map( object ),
	};
	if ( o.geometry ) {

		out.geometry = geometry( o.geometry );
		out.materials = [ o.material ].flat().map( material );

	}

	return out;

}

export function clip( c ) {

	return {
		name: c.name,
		duration: number( c.duration ),
		tracks: c.tracks.map( ( t ) => ( { name: t.name, type: t.ValueTypeName, times: f32( t.times ), values: f32( t.values ) } ) ),
	};

}

// Bytes with no pattern, the same for the same length.
export function noise( length ) {

	let state = 1;
	return Buffer.from( Array.from( { length }, () => ( state = Math.imul( state, 48271 ) >>> 0 ) / 2 ** 24 ) );

}

// `CompressedTextureLoader~TexData`.
export const compressed = ( { width, height, format, mipmapCount, isCubemap, mipmaps } ) => ( {
	width, height, format, mipmapCount, isCubemap: isCubemap === true,
	mipmaps: mipmaps.map( ( m ) => [ m.width, m.height, array( m.data ) ] ),
} );
