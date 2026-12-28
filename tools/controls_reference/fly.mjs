// What `tools/fly_controls_reference.mjs` does not cover: `change` as an
// event, connect / disconnect, and controls on the whole window.

const CAMERA = { lookAt: [ - 1, 1.5, 0.5 ] };

const frames = ( n ) => Array.from( { length: n }, () => [ 'update', { delta: 0.1 } ] );

const steer = [
	[ 'set', { field: 'rollSpeed', value: 0.5 } ],
	[ 'move', { x: 620, y: 130 } ], ...frames( 2 ),
	[ 'down', { x: 620, y: 130 } ], ...frames( 2 ),
	[ 'up', { x: 620, y: 130 } ],
	[ 'move', { x: 400, y: 250 } ], ...frames( 2 )
];

export const scenarios = {

	steer: { setup: { camera: CAMERA }, steps: steer },
	whole_window: { setup: { camera: CAMERA, wholeWindow: true }, steps: steer },

	disconnect: { setup: { camera: CAMERA }, steps: [
		[ 'keydown', { code: 'KeyW' } ], ...frames( 1 ),
		[ 'disconnect' ],
		// Still held.
		[ 'keyup', { code: 'KeyW' } ], ...frames( 1 ),
		[ 'down', { button: 'right', x: 10, y: 10 } ], [ 'move', { x: 10, y: 10 } ], ...frames( 1 ),
		[ 'connect', { width: 400, height: 300 } ],
		[ 'keyup', { code: 'KeyW' } ], [ 'move', { x: 100, y: 100 } ], ...frames( 2 )
	] }

};
