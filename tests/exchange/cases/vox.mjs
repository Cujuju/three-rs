import { array, object } from '../describe.mjs';

export const binary = true;

const u32 = ( ...values ) => Buffer.from( Uint32Array.from( values ).buffer );
const string = ( s ) => Buffer.concat( [ u32( s.length ), Buffer.from( s, 'latin1' ) ] );
const dict = ( d ) => Buffer.concat( [ u32( Object.keys( d ).length ), ...Object.entries( d ).flat().map( string ) ] );
const chunk = ( id, ...parts ) => {

	const body = Buffer.concat( parts );
	return Buffer.concat( [ Buffer.from( id ), u32( body.length, 0 ), body ] );

};

const vox = ( version, ...chunks ) => Buffer.concat( [ Buffer.from( 'VOX ' ), u32( version ), chunk( 'MAIN' ), ...chunks ] );

const model = ( size, voxels ) => Buffer.concat( [
	chunk( 'SIZE', u32( ...size ) ),
	chunk( 'XYZI', u32( voxels.length ), Buffer.from( voxels.flat() ) ),
] );
const palette = ( f ) => chunk( 'RGBA', u32( ...Array.from( { length: 256 }, ( _, i ) => f( i ) ) ) );
const transform = ( id, child, attributes, ...frames ) => chunk( 'nTRN', u32( id ), dict( attributes ), u32( child, 0xffffffff, 0, frames.length ), ...frames.map( dict ) );
const group = ( id, ...children ) => chunk( 'nGRP', u32( id ), dict( {} ), u32( children.length, ...children ) );
const shape = ( id, ...models ) => chunk( 'nSHP', u32( id ), dict( {} ), u32( models.length ), ...models.flatMap( ( m ) => [ u32( m ), dict( { _f: '0' } ) ] ) );

const L_SHAPE = model( [ 3, 2, 4 ], [ [ 0, 0, 0, 1 ], [ 1, 0, 0, 1 ], [ 2, 0, 0, 7 ], [ 0, 0, 1, 1 ], [ 0, 1, 1, 200 ], [ 0, 0, 3, 255 ] ] );
const CUBE = model( [ 2, 2, 2 ], [ 0, 1 ].flatMap( ( x ) => [ 0, 1 ].flatMap( ( y ) => [ [ x, y, 0, 9 ], [ x, y, 1, 9 ] ] ) ) );

export const cases = async ( { addon } ) => {

	const { VOXLoader, buildMesh, buildData3DTexture } = await addon( 'loaders/VOXLoader.js' );
	const parse = ( data ) => {

		const { chunks, scene } = new VOXLoader().parse( data );
		return {
			chunks: chunks.map( ( c ) => {

				const { image: { data, width, height, depth } } = buildData3DTexture( c );
				return {
					size: [ c.size.x, c.size.y, c.size.z ],
					data: array( c.data ),
					palette: array( Uint32Array.from( c.palette ) ),
					mesh: object( buildMesh( c ) ),
					texture: { size: [ width, height, depth ], data: array( data ) },
				};

			} ),
			scene: scene && object( scene ),
		};

	};

	const file = ( name, ...chunks ) => ( { name, input: vox( 200, ...chunks ), parse } );
	const turned = ( r ) => file( `rotation_${ r }`, L_SHAPE, transform( 0, 1, {}, { _r: r, _t: '4 -5 6' } ), shape( 1, 0 ) );
	return [
		{ name: 'menger', asset: 'models/vox/menger.vox', parse },
		{ name: 'monu10', asset: 'models/vox/monu10.vox', parse },
		{ name: 'teapot', asset: 'models/vox/teapot.vox', parse },
		{ name: 'version_150', input: vox( 150, L_SHAPE ), parse },
		file( 'last_palette_applies_to_all', L_SHAPE, palette( ( i ) => i * 0x010203 ), CUBE, palette( ( i ) => 0xff000000 + i * 0x030201 ), chunk( 'NOTE', u32( 1, 2, 3 ) ) ),
		file( 'black_palette_has_no_colors', CUBE, palette( () => 0xff000000 ) ),
		file( 'voxels_outside_the_grid', model( [ 2, 2, 2 ], [ [ 3, 0, 0, 1 ], [ 0, 0, 9, 1 ], [ 1, 1, 1, 0 ] ] ) ),
		file( 'no_voxels', model( [ 2, 3, 4 ], [] ) ),
		file( 'zero_size', model( [ 0, 3, 4 ], [ [ 0, 0, 0, 1 ] ] ) ),
		...[ '4', '40', '17', '100', '0', '15', 'x' ].map( turned ),
		file( 'scene', L_SHAPE, CUBE,
			transform( 0, 1, { _name: 'root' }, {} ),
			group( 1, 2, 4, 6, 8 ),
			transform( 2, 3, { _name: 'first' }, { _t: '1 2 3' } ), shape( 3, 0 ),
			transform( 4, 5, { _name: 'both' }, { _t: '-1 0 7', _r: '33' }, { _t: '9 9 9' } ), shape( 5, 0, 1 ),
			transform( 6, 7, { _name: 'plain' } ), shape( 7, 1, 0 ),
			shape( 8, 1 ) ),
		file( 'short_translation', CUBE, transform( 0, 1, {}, { _t: '1  2' } ), shape( 1, 0 ) ),
		file( 'missing_node', CUBE, transform( 0, 5, {}, {} ) ),
		file( 'missing_root', CUBE, shape( 1, 0 ) ),
		file( 'missing_model', CUBE, shape( 0, 3 ) ),
		file( 'shared_node', CUBE, group( 0, 1, 1 ), shape( 1, 0 ) ),
		file( 'cyclic_scene', CUBE, group( 0, 0 ) ),
		file( 'voxels_before_size', chunk( 'XYZI', u32( 0 ) ), CUBE ),
		file( 'huge_size', model( [ 0xffffffff, 0xffffffff, 2 ], [] ) ),
		{ name: 'cut_short', input: vox( 200, CUBE ).subarray( 0, - 1 ), parse },
		{ name: 'unsupported_version', input: vox( 151, CUBE ), parse },
		{ name: 'not_vox', input: Buffer.from( 'XOV \x96\0\0\0' ), parse },
	];

};
