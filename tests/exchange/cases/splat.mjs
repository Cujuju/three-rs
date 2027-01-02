import { geometry } from '../describe.mjs';

export const binary = true;

// Rows of center, scale, RGBA and a w, x, y, z quaternion in bytes.
function splat( rows ) {

	return Buffer.concat( rows.map( ( { center = [ 1, 2, 3 ], scale = [ 0.1, 0.2, 0.3 ], color = [ 1, 2, 3, 4 ], rotation = [ 255, 128, 128, 128 ] } ) => {

		const row = Buffer.alloc( 32 );
		[ ...center, ...scale ].forEach( ( v, i ) => row.writeFloatLE( v, i * 4 ) );
		row.set( [ ...color, ...rotation ], 24 );
		return row;

	} ) );

}

export const cases = async ( { addon } ) => {

	const { SPLATLoader } = await addon( 'loaders/SPLATLoader.js' );
	const parse = ( data ) => geometry( new SPLATLoader().parse( data ) );

	return [
		{ name: 'millipede', asset: 'models/splat/millipede.splat', parse },
		{ name: 'rotations', input: splat( [
			{},
			{ rotation: [ 200, 10, 90, 250 ], scale: [ 1, 1e-6, 30 ] },
			{ rotation: [ 0, 255, 0, 255 ], center: [ - 1e10, 1e-10, - 0 ] },
			// A quaternion of length zero.
			{ rotation: [ 128, 128, 128, 128 ] },
		] ), parse },
		{ name: 'empty', input: '', parse },
		{ name: 'partial_row', input: splat( [ {} ] ).subarray( 0, 31 ), parse },
	];

};
