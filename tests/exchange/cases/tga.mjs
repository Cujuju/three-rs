import { array } from '../describe.mjs';

export const binary = true;

// Deterministic bytes.
let state = 1;
const random = () => ( state = Math.imul( state, 48271 ) >>> 0 ) / 2 ** 32;
const noise = ( length ) => Buffer.from( Array.from( { length }, () => random() * 256 ) );

const ID_BYTES = 3, PALETTE_ENTRIES = 16;
const TOP = 0x20, RIGHT = 0x10;

// Seven by five texels, after an ID field to skip.
function tga( type, bits, flags, { firstEntry = 0, edit = () => {} } = {} ) {

	const [ width, height ] = [ 7, 5 ];
	const indexed = type % 8 === 1;
	const header = Buffer.alloc( 18 );
	header[ 0 ] = ID_BYTES;
	header[ 1 ] = indexed ? 1 : 0;
	header[ 2 ] = type;
	if ( indexed ) {

		header.writeUInt16LE( firstEntry, 3 );
		header.writeUInt16LE( PALETTE_ENTRIES, 5 );
		header[ 7 ] = 24;

	}

	header.writeUInt16LE( width, 12 );
	header.writeUInt16LE( height, 14 );
	header[ 16 ] = bits;
	header[ 17 ] = flags;
	edit( header );
	const pixel = () => indexed ? Buffer.from( [ firstEntry + random() * PALETTE_ENTRIES ] ) : noise( bits / 8 );
	const body = [];
	for ( let left = width * height; left > 0; ) {

		// Packets of up to nine, across the ends of rows.
		const count = type > 8 ? Math.min( left, Math.ceil( random() * 9 ) ) : left;
		const run = type > 8 && random() < 0.5;
		if ( type > 8 ) body.push( Buffer.from( [ count - 1 | ( run ? 128 : 0 ) ] ) );
		for ( let i = 0; i < ( run ? 1 : count ); i ++ ) body.push( pixel() );
		left -= count;

	}

	return Buffer.concat( [ header, noise( ID_BYTES ), indexed ? noise( PALETTE_ENTRIES * 3 ) : Buffer.alloc( 0 ), ...body ] );

}

export const cases = async ( { addon } ) => {

	const { TGALoader } = await addon( 'loaders/TGALoader.js' );
	const parse = ( bytes ) => {

		const { width, height, data } = new TGALoader().parse( bytes );
		return { width, height, data: array( data ) };

	};

	const file = ( name, ...args ) => ( { name, input: tga( ...args ), parse } );
	const edited = ( name, edit ) => file( name, 2, 24, 0, { edit } );
	return [
		{ name: 'crate_color8', asset: 'textures/crate_color8.tga', parse },
		{ name: 'crate_grey8', asset: 'textures/crate_grey8.tga', parse },
		file( 'indexed', 1, 8, 0 ),
		file( 'palette_from_entry_100', 1, 8, TOP, { firstEntry: 100 } ),
		file( 'indices_below_the_palette', 1, 8, TOP, { edit: ( header ) => header.writeUInt16LE( 4, 3 ) } ),
		file( 'rgb16', 2, 16, TOP ),
		file( 'rgb24', 2, 24, RIGHT ),
		file( 'rgb32', 2, 32, TOP | RIGHT | 8 ),
		file( 'grey16', 3, 16, 0 ),
		file( 'rle_indexed', 9, 8, TOP ),
		file( 'rle_rgb16', 10, 16, 0 ),
		file( 'rle_rgb24', 10, 24, TOP ),
		file( 'rle_rgb32', 10, 32, RIGHT ),
		file( 'rle_grey8', 11, 8, TOP | RIGHT ),
		file( 'rle_grey16', 11, 16, TOP ),
		{ name: 'cut_short', input: tga( 2, 24, TOP ).subarray( 0, 60 ), parse },
		edited( 'no_data', ( header ) => header[ 2 ] = 0 ),
		edited( 'unknown_type', ( header ) => header[ 2 ] = 7 ),
		edited( 'palette_without_indices', ( header ) => header[ 1 ] = 1 ),
		edited( 'no_width', ( header ) => header.writeUInt16LE( 0, 12 ) ),
		edited( 'pixel_size_12', ( header ) => header[ 16 ] = 12 ),
		file( 'grey24', 3, 24, 0 ),
	];

};
