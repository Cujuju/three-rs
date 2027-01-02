import { compressed, noise } from '../describe.mjs';

export const binary = true;

const MIPMAPCOUNT = 0x20000, CUBEMAP = 0x200, ALL_FACES = 0xfc00;
const MASKS = [ 0xff0000, 0xff00, 0xff, 0xff000000 ];

// `bytes( width, height )` is the size of a level.
function dds( fourCC, bytes, { width = 16, height = 16, levels = 1, caps2 = 0, bits = 0, masks = [], extended = [], edit = () => {} } = {} ) {

	const header = new Uint32Array( 32 );
	header.set( [ 0x20534444, 124, MIPMAPCOUNT, height, width ] );
	header[ 7 ] = levels;
	header[ 21 ] = Buffer.from( fourCC ).readUInt32LE();
	header[ 22 ] = bits;
	header.set( masks, 23 );
	header[ 28 ] = caps2;
	edit( header );
	let size = 0;
	for ( let i = 0; i < levels; i ++ ) size += bytes( Math.max( width >> i, 1 ), Math.max( height >> i, 1 ) );
	return Buffer.concat( [ header, new Uint32Array( extended ) ].map( ( words ) => Buffer.from( words.buffer ) )
		.concat( noise( size * ( caps2 & CUBEMAP ? 6 : 1 ) ) ) );

}

const blocks = ( bytes ) => ( width, height ) => Math.ceil( width / 4 ) * Math.ceil( height / 4 ) * bytes;
const texels = ( bytes ) => ( width, height ) => width * height * bytes;

export const cases = async ( { addon, assets } ) => {

	const { DDSLoader } = await addon( 'loaders/DDSLoader.js' );
	const parse = ( bytes ) => compressed( new DDSLoader().parse( bytes, true ) );
	const baseOnly = ( bytes ) => compressed( new DDSLoader().parse( bytes, false ) );

	const file = ( name, ...args ) => ( { name, input: dds( ...args ), parse } );
	const dxt1 = ( name, options ) => file( name, 'DXT1', blocks( 8 ), options );
	return [
		...assets( 'textures/compressed', '.dds', parse ),
		dxt1( 'cube_mips', { caps2: CUBEMAP | ALL_FACES, levels: 5 } ),
		dxt1( 'sizes_off_the_block', { width: 20, height: 12, levels: 5 } ),
		file( 'etc1', 'ETC1', blocks( 8 ) ),
		file( 'rgb24', '\0\0\0\0', texels( 3 ), { width: 5, height: 3, levels: 3, bits: 24, masks: MASKS } ),
		{ name: 'base_level_only', input: dds( 'DXT5', blocks( 16 ), { levels: 3 } ), parse: baseOnly, options: { baseOnly: true } },
		dxt1( 'missing_faces', { caps2: CUBEMAP | 0x400 } ),
		file( 'unknown_four_cc', 'DXT9', blocks( 8 ) ),
		file( 'dx10_bc7', 'DX10', blocks( 16 ), { extended: [ 98, 3, 0, 1, 0 ] } ),
		dxt1( 'not_dds', { edit: ( header ) => header[ 0 ] = 0 } ),
		dxt1( 'huge', { edit: ( header ) => header[ 3 ] = header[ 4 ] = 0x10000 } ),
		{ name: 'cut_short', input: dds( 'DXT1', blocks( 8 ) ).subarray( 0, - 1 ), parse },
		{ name: 'header_cut_short', input: dds( 'DXT1', blocks( 8 ) ).subarray( 0, 100 ), parse },
	];

};
