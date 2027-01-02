import { compressed, noise } from '../describe.mjs';

export const binary = true;

const BC1 = 0x83f0;
const KEY_VALUE_BYTES = 8;

function ktx( { width = 8, height = 8, faces = 1, levels = 1, glType = 0, format = BC1, depth = 0, elements = 0, bigEndian = false } = {} ) {

	const u32 = ( ...values ) => {

		const bytes = Buffer.alloc( values.length * 4 );
		values.forEach( ( v, i ) => bigEndian ? bytes.writeUInt32BE( v, i * 4 ) : bytes.writeUInt32LE( v, i * 4 ) );
		return bytes;

	};

	const images = Array.from( { length: levels }, ( _, i ) => {

		const size = ( n ) => Math.ceil( Math.max( n >> i, 1 ) / 4 );
		const bytes = size( width ) * size( height ) * 8;
		return Buffer.concat( [ u32( bytes ), noise( bytes * faces ) ] );

	} );
	return Buffer.concat( [
		Buffer.from( '\xABKTX 11\xBB\r\n\x1A\n', 'latin1' ),
		u32( 0x04030201, glType, 1, 0, format, 0x1907, width, height, depth, elements, faces, levels, KEY_VALUE_BYTES ),
		noise( KEY_VALUE_BYTES ), ...images,
	] );

}

export const cases = async ( { addon, assets } ) => {

	const { KTXLoader } = await addon( 'loaders/KTXLoader.js' );
	const parse = ( bytes ) => compressed( new KTXLoader().parse( bytes, true ) );

	const file = ( name, options ) => ( { name, input: ktx( options ), parse } );
	return [
		...assets( 'textures/compressed', '.ktx', parse ),
		file( 'mips', { levels: 4 } ),
		file( 'sizes_off_the_block', { width: 20, height: 12, levels: 5 } ),
		file( 'big_endian', { levels: 4, bigEndian: true } ),
		// Of more levels, three would take faces for levels.
		file( 'cube', { faces: 6 } ),
		{ name: 'cut_short', input: ktx().subarray( 0, - 1 ), parse },
		{ name: 'header_cut_short', input: ktx().subarray( 0, 60 ), parse },
	];

};
