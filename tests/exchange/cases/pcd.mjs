import { geometry } from '../describe.mjs';

export const binary = true;

const pcd = ( { fields = 'x y z', size = '4 4 4', type = 'F F F', count = '1 1 1', points = 'WIDTH 2\nHEIGHT 1\nPOINTS 2', data = 'ascii', eol = '\n', head = '# .PCD v.7\n' } ) =>
	[ `${ head }VERSION .7`, fields && `FIELDS ${ fields }`, size && `SIZE ${ size }`, type && `TYPE ${ type }`, count && `COUNT ${ count }`, points, `DATA ${ data }`, '' ]
		.filter( ( line, i, all ) => line || i === all.length - 1 ).join( '\n' ).replaceAll( '\n', eol );

const RICH = {
	fields: 'x y z rgb normal_x normal_y normal_z intensity label ring',
	size: '4 8 2 4 4 4 4 1 4 1',
	type: 'F F I F F F F U U U',
	count: '1 1 1 1 1 1 1 1 1 3',
};

const floats = ( header, ...values ) => Buffer.concat( [ Buffer.from( header ), Buffer.from( Float32Array.from( values ).buffer ) ] );

function everyField( littleEndian ) {

	const body = new DataView( new ArrayBuffer( 2 * 38 ) );
	for ( let i = 0, at = 0; i < 2; i ++, at += 38 ) {

		body.setFloat32( at, i + 0.5, littleEndian );
		body.setFloat64( at + 4, i / 3, littleEndian );
		body.setInt16( at + 12, - 300 - i, littleEndian );
		[ 10, 100 + i, 250, 0 ].forEach( ( c, k ) => body.setUint8( at + 14 + k, c ) );
		[ 0, 0.6, 0.8 ].forEach( ( n, k ) => body.setFloat32( at + 18 + k * 4, n, littleEndian ) );
		body.setUint8( at + 30, 200 + i );
		body.setUint32( at + 31, 4000000000 + i, littleEndian );
		[ 0, 1, 2 ].forEach( ( k ) => body.setUint8( at + 35 + k, k ) );

	}

	return Buffer.concat( [ Buffer.from( pcd( { ...RICH, data: 'binary' } ) ), Buffer.from( body.buffer ) ] );

}

// 24 bytes: a literal run of 4, then a back reference of 20 over it.
function compressed( { body = [ 3, 0, 0, 128, 63, 7 << 5, 11, 3 ], from = body.length, to = 24 } = {} ) {

	return Buffer.concat( [ Buffer.from( pcd( { data: 'binary_compressed' } ) ), Buffer.from( Uint32Array.of( from, to ).buffer ), Buffer.from( body ) ] );

}

export const cases = async ( { addon } ) => {

	const { PCDLoader } = await addon( 'loaders/PCDLoader.js' );
	const parse = ( data, options ) => {

		// Three logs a bounding sphere that is NaN, and returns the points.
		console.error = () => {};
		const points = Object.assign( new PCDLoader(), options ).parse( data );
		const { size, vertexColors, transparent, sizeAttenuation } = points.material;
		return { geometry: geometry( points.geometry ), material: { size, vertexColors, transparent, sizeAttenuation } };

	};

	const file = ( name, input, options ) => ( { name, input, options, parse } );
	const model = ( name, asset ) => ( { name, asset: `models/pcd/${ asset }.pcd`, parse } );
	return [
		model( 'simple', 'ascii/simple' ),
		model( 'zaghetto', 'binary/Zaghetto' ),
		model( 'zaghetto_8bit', 'binary/Zaghetto_8bit' ),
		model( 'pcl_logo', 'binary_compressed/pcl_logo' ),
		file( 'ascii_every_field', pcd( RICH ) + '1 2 3 4.2108e+06 0 0 1 7.5 12 0 0 0\n\n4 5 6 nan 0 1 0 8 0x1f\n' ),
		file( 'ascii_columns_follow_the_counts', pcd( { fields: 'x _ y z', size: '4 1 4 4', type: 'F U F F', count: '1 2 1 1' } ) + '1 8 9 2 3\n4 8 9 5 6\n' ),
		file( 'ascii_count_is_not_a_number', pcd( { count: '1 a 1' } ) + '1 2 3\n' ),
		file( 'ascii_runs_of_whitespace', pcd( {} ) + '  1   2\t3  \n \n4 5 6\n' ),
		file( 'ascii_integer_rgb', pcd( { fields: 'x y z rgb', size: '4 4 4 4', type: 'F F F U', count: '1 1 1 1' } ) + '1 2 3 16711935\n1 2 3 -1\n' ),
		file( 'ascii_crlf', pcd( { eol: '\r\n' } ) + '1 2 3\r\n4 5 6\r\n\r\n' ),
		file( 'ascii_no_count', pcd( { count: '' } ).toLowerCase() + '1 2 3\n4 5 6\n' ),
		file( 'ascii_unicode_comment', pcd( { head: '# caf\u00e9 \u{1f600}\n' } ) + '1 2 3\n4 5 6\n' ),
		file( 'ascii_rgb_without_type', pcd( { fields: 'rgb', type: '' } ) + '1\n' ),
		file( 'ascii_no_y', pcd( { fields: 'x z' } ) + '1 2\n' ),
		file( 'no_data', 'FIELDS x y z\n' ),
		file( 'data_first', 'DATA ascii\n1 2 3\n' ),
		file( 'unknown_data', pcd( { data: 'zip' } ) + 'abc' ),
		file( 'binary_every_field', everyField( true ) ),
		file( 'binary_big_endian', everyField( false ), { littleEndian: false } ),
		file( 'binary_width_height', floats( pcd( { data: 'binary', points: 'WIDTH 2\nHEIGHT 1' } ), 1, 2, 3, 4, 5, 6 ) ),
		file( 'binary_short', floats( pcd( { data: 'binary' } ), 1, 2, 3, 4, 5 ) ),
		file( 'binary_no_size', floats( pcd( { data: 'binary', size: '' } ), 1, 2, 3, 4, 5, 6 ) ),
		file( 'binary_no_type', floats( pcd( { data: 'binary', type: '' } ), 1, 2, 3, 4, 5, 6 ) ),
		file( 'binary_unknown_type', floats( pcd( { data: 'binary', type: 'F Q F' } ), 1, 2, 3, 4, 5, 6 ) ),
		file( 'binary_missing_y', floats( pcd( { data: 'binary', fields: 'x z', size: '4 4', type: 'F F', count: '1 1' } ), 1, 2, 3, 4 ) ),
		file( 'compressed', compressed() ),
		file( 'compressed_small_output', compressed( { to: 20 } ) ),
		file( 'compressed_bad_reference', compressed( { body: [ 3, 0, 0, 128, 63, 1 << 5, 9 ] } ) ),
		file( 'compressed_cut_literal', compressed( { body: [ 9, 1, 2 ] } ) ),
		file( 'compressed_empty', compressed( { body: [] } ) ),
		file( 'compressed_short', compressed( { from: 40 } ) ),
	];

};
