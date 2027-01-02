import { compressed, noise } from '../describe.mjs';

export const binary = true;

const V2_4BPP = 25, V3_RGB_4BPP = 2;

// Blocks of four by four texels, and never fewer than two a side.
function levels( width, height, count, faces ) {

	const size = ( n, i ) => Math.max( Math.max( n >> i, 1 ) / 4, 2 );
	return Array.from( { length: count }, ( _, i ) => noise( size( width, i ) * size( height, i ) * 8 * faces ) );

}

const words = ( ...values ) => Buffer.from( new Uint32Array( values ).buffer );
const METADATA = 12;

function v3( { format = V3_RGB_4BPP, width = 32, height = 16, faces = 1, count = 6, magic = 0x03525650 } = {} ) {

	return Buffer.concat( [
		words( magic, 0, format, 0, 0, 0, height, width, 1, 1, faces, count, METADATA ),
		noise( METADATA ), ...levels( width, height, count, faces ),
	] );

}

function v2( { type = V2_4BPP, width = 16, height = 32, faces = 1, count = 6, alpha = 0 } = {} ) {

	return Buffer.concat( [
		words( 52, height, width, count - 1, type, 0, 4, 0, 0, 0, alpha, 0x21525650, faces ),
		...levels( width, height, count, faces ),
	] );

}

export const cases = async ( { addon, assets } ) => {

	const { PVRLoader } = await addon( 'loaders/PVRLoader.js' );
	const parse = ( bytes ) => compressed( new PVRLoader().parse( bytes, true ) );

	return [
		...assets( 'textures/compressed', '.pvr', parse ),
		{ name: 'v3_mips_to_one_texel', input: v3(), parse },
		{ name: 'v3_cube_mips', input: v3( { width: 16, faces: 6, count: 5 } ), parse },
		{ name: 'v2_mips_to_one_texel', input: v2(), parse },
		{ name: 'v2_alpha', input: v2( { alpha: 0xff } ), parse },
		{ name: 'v3_unknown_format', input: v3( { format: 7 } ), parse },
		{ name: 'v2_unknown_format', input: v2( { type: 1 } ), parse },
		{ name: 'not_pvr', input: v3( { magic: 1 } ), parse },
		{ name: 'cut_short', input: v3().subarray( 0, - 1 ), parse },
		{ name: 'header_cut_short', input: v3().subarray( 0, 40 ), parse },
	];

};
