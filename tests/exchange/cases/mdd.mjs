import { clip, f32 } from '../describe.mjs';

export const binary = true;

function mdd( frames, points, times, values ) {

	const out = Buffer.alloc( 8 + 4 * ( times.length + values.length ) );
	out.writeUInt32BE( frames, 0 );
	out.writeUInt32BE( points, 4 );
	[ ...times, ...values ].forEach( ( v, i ) => out.writeFloatBE( v, 8 + i * 4 ) );
	return out;

}

export const cases = async ( { addon } ) => {

	const { MDDLoader } = await addon( 'loaders/MDDLoader.js' );
	const parse = ( data ) => {

		const { clip: animation, morphTargets } = new MDDLoader().parse( data );
		return {
			clip: clip( animation ),
			morphTargets: morphTargets.map( ( { name, itemSize, array } ) => ( { name, attribute: { itemSize, array: f32( array ) } } ) ),
		};

	};

	const values = Array.from( { length: 18 }, ( _, i ) => i * 0.3 - 2 );
	return [
		{ name: 'cube', asset: 'models/mdd/cube.mdd', parse },
		{ name: 'two_frames', input: mdd( 2, 3, [ 0, 0.1 ], values ), parse },
		{ name: 'no_points', input: mdd( 2, 0, [ 0, 0.1 ], [] ), parse },
		{ name: 'trailing_bytes', input: mdd( 1, 3, [ 0.5 ], values ), parse },
		{ name: 'cut_short', input: mdd( 2, 3, [ 0, 0.1 ], values.slice( 1 ) ), parse },
		{ name: 'absurd_frame_count', input: mdd( 0xffffffff, 3, [ 0, 0.1 ], values ), parse },
		{ name: 'empty', input: '', parse },
	];

};
