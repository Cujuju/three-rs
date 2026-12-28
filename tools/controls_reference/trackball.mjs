import { randomSteps, render, set, update, wheel } from './random.mjs';

const ORTHOGRAPHIC = { type: 'orthographic', zoom: 1.5 };

const frames = ( n ) => Array.from( { length: n }, () => [ 'update' ] );

const drags = [ 'left', 'middle', 'right' ].flatMap( ( button ) => [
	[ 'down', { button, x: 400, y: 250 } ],
	[ 'move', { button, x: 460, y: 220 } ],
	...frames( 2 ),
	[ 'move', { button, x: 440, y: 300 } ],
	[ 'update' ],
	[ 'up', { button, x: 440, y: 300 } ],
	...frames( 3 )
] );

const touch = ( op, id, x, y ) => [ op, { type: 'touch', id, x, y } ];

const twoFingers = [
	touch( 'down', 1, 300, 200 ),
	touch( 'move', 1, 340, 210 ),
	...frames( 2 ),
	touch( 'down', 2, 500, 320 ),
	...frames( 1 ),
	touch( 'move', 2, 560, 300 ),
	...frames( 1 ),
	touch( 'move', 1, 300, 260 ),
	...frames( 2 ),
	touch( 'down', 3, 100, 100 ),
	touch( 'move', 3, 120, 140 ),
	...frames( 1 ),
	touch( 'up', 3, 120, 140 ),
	touch( 'up', 1, 300, 260 ),
	touch( 'move', 2, 500, 250 ),
	...frames( 2 ),
	touch( 'up', 2, 500, 250 ),
	...frames( 2 )
];

const others = [
	wheel, update, update, render,
	set( 'staticMoving', true, false ), set( 'noPan', true, false ), set( 'noRotate', true, false, false ),
	( next ) => [ 'keydown', { code: [ 'KeyA', 'KeyS', 'KeyD', 'KeyW' ][ Math.floor( next() * 4 ) ] } ],
	() => [ 'keyup', { code: 'KeyA' } ]
];

export const scenarios = {

	drags: { steps: drags },
	drags_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: drags },
	drags_static: { steps: [ [ 'set', { field: 'staticMoving', value: true } ], ...drags ] },

	keys: { steps: [
		[ 'keydown', { code: 'KeyD' } ],
		// A repeat, and another key while one is held.
		[ 'keydown', { code: 'KeyD' } ],
		[ 'keydown', { code: 'KeyA' } ],
		...drags.slice( 0, 6 ),
		[ 'keyup', { code: 'KeyD' } ],
		// An unbound key uses up the press.
		[ 'keydown', { code: 'KeyW' } ],
		[ 'keydown', { code: 'KeyS' } ],
		...drags.slice( 0, 6 ),
		[ 'keyup', { code: 'KeyW' } ],
		[ 'set', { field: 'noZoom', value: true } ],
		[ 'keydown', { code: 'KeyS' } ],
		...drags.slice( 0, 6 )
	] },

	wheel_and_limits: { steps: [
		[ 'wheel', { dy: 100 } ], ...frames( 2 ),
		[ 'wheel', { dy: - 3, mode: 'line' } ], ...frames( 1 ),
		[ 'wheel', { dy: 1, mode: 'page' } ], ...frames( 1 ),
		[ 'set', { field: 'maxDistance', value: 6 } ], ...frames( 2 ),
		[ 'set', { field: 'maxDistance', value: 100 } ],
		[ 'set', { field: 'minDistance', value: 9 } ], ...frames( 2 ),
		[ 'set', { field: 'noZoom', value: true } ],
		[ 'wheel', { dy: 100 } ], ...frames( 1 )
	] },
	wheel_and_limits_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: [
		[ 'wheel', { dy: 100 } ], ...frames( 2 ),
		[ 'set', { field: 'maxZoom', value: 1.2 } ], [ 'wheel', { dy: - 400 } ], ...frames( 2 ),
		[ 'set', { field: 'maxZoom', value: 10 } ], [ 'set', { field: 'minZoom', value: 1.4 } ], ...frames( 2 )
	] },

	two_fingers: { steps: twoFingers },
	two_fingers_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: twoFingers },
	two_finger_roll: { steps: [ [ 'set', { field: 'multiTouchRoll', value: true } ], [ 'set', { field: 'rollSpeed', value: 1.5 } ], ...twoFingers ] },

	reset: { setup: { camera: ORTHOGRAPHIC }, steps: [
		...drags, [ 'wheel', { dy: 100 } ], [ 'update' ],
		[ 'call', { method: 'reset' } ], ...frames( 2 )
	] },

	disabled: { steps: [
		...drags.slice( 0, 3 ),
		[ 'set', { field: 'enabled', value: false } ],
		...drags.slice( 3 ),
		[ 'wheel', { dy: 100 } ],
		[ 'update' ]
	] },

	disconnect: { steps: [
		...drags,
		[ 'disconnect' ],
		...drags.slice( 0, 6 ), [ 'wheel', { dy: 100 } ], [ 'update' ],
		[ 'connect', { width: 400, height: 300 } ],
		...drags
	] },

	cancel: { steps: [
		[ 'down', { x: 400, y: 250 } ], [ 'move', { x: 420, y: 250 } ], [ 'cancel', { x: 420, y: 250 } ],
		[ 'move', { x: 460, y: 250 } ], ...frames( 2 ),
		[ 'up', { x: 460, y: 250 } ], [ 'move', { x: 500, y: 250 } ], ...frames( 2 )
	] },

	parent: { setup: { camera: { parent: { position: [ 1, - 2, 0.5 ], quaternion: [ 0.1, 0.3, - 0.2, 0.9 ] } } }, steps: drags },

	random_mouse: { steps: randomSteps( { seed: 31, count: 90, others } ) },
	random_mouse_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: randomSteps( { seed: 32, count: 90, others } ) },
	random_touch: { steps: randomSteps( { seed: 33, count: 90, type: 'touch', pointers: 3, others: [ update, update, set( 'multiTouchRoll', true, false ) ] } ) }

};
