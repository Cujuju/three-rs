import { random } from './random.mjs';

const CAMERA = { position: [ 1, 1.6, 4 ], lookAt: [ - 1, 1, - 2 ] };

const look = ( dx, dy ) => [ 'mousemove', { dx, dy } ];
const walk = ( method, distance ) => [ 'call', { method, args: [ distance ] } ];

// Radians kept clear of the poles, where one rounding error in the matrix turns
// `asin` by 1.5e-8. `look` covers the poles.
const POLE_MARGIN = 0.05;

const next = random( 51 );
const wander = Array.from( { length: 60 }, () => {

	const r = next();
	if ( r < 0.6 ) return look( Math.round( ( next() - 0.5 ) * 400 ), Math.round( ( next() - 0.5 ) * 400 ) );
	if ( r < 0.8 ) return [ 'render' ];
	return walk( r < 0.9 ? 'moveForward' : 'moveRight', next() * 2 - 1 );

} );

export const scenarios = {

	look: { setup: { camera: CAMERA }, steps: [
		look( 50, 20 ),
		[ 'call', { method: 'lock', args: [] } ],
		[ 'lockchange', { locked: true } ],
		look( 50, 20 ), look( - 200, 90 ),
		// Past straight down and straight up.
		look( 0, 2000 ), look( 10, - 4000 ),
		[ 'set', { field: 'pointerSpeed', value: 2.5 } ],
		[ 'mousemove', { dx: 30, dy: 40, leavePole: true } ],
		[ 'set', { field: 'minPolarAngle', value: 1 } ], [ 'set', { field: 'maxPolarAngle', value: 2 } ],
		look( 0, 2000 ), look( 0, - 4000 ),
		[ 'call', { method: 'unlock' } ],
		[ 'lockchange', { locked: false } ],
		look( 50, 20 ),
		[ 'call', { method: 'lock', args: [ true ] } ]
	] },

	move: { setup: { camera: CAMERA }, steps: [
		walk( 'moveForward', 2 ), walk( 'moveRight', - 1.5 ),
		[ 'lockchange', { locked: true } ],
		look( 300, - 250 ),
		// Reads the matrix from before the look until it is updated.
		walk( 'moveForward', 1 ), [ 'render' ], walk( 'moveForward', 1 ), walk( 'moveRight', 1 ),
		[ 'set', { field: 'enabled', value: false } ],
		walk( 'moveForward', 1 ), walk( 'moveRight', 1 ), look( 10, 10 )
	] },

	disconnect: { setup: { camera: CAMERA }, steps: [
		[ 'lockchange', { locked: true } ], look( 10, 10 ),
		[ 'disconnect' ], look( 10, 10 ), [ 'lockchange', { locked: false } ],
		[ 'connect', { width: 800, height: 500 } ], look( 10, 10 ), [ 'lockchange', { locked: false } ], look( 10, 10 )
	] },

	wander: { setup: { camera: CAMERA }, steps: [
		[ 'set', { field: 'minPolarAngle', value: POLE_MARGIN } ],
		[ 'set', { field: 'maxPolarAngle', value: Math.PI - POLE_MARGIN } ],
		[ 'lockchange', { locked: true } ],
		...wander
	] }

};
