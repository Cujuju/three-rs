// What `tools/orbit_controls_reference.mjs` does not cover: events, touch, the
// cursor, the public methods, and a camera with a parent.

import { randomSteps, render, set, update, wheel } from './random.mjs';

const ORTHOGRAPHIC = { type: 'orthographic', zoom: 1.5 };
const PARENT = { position: [ 1, - 2, 0.5 ], quaternion: [ 0.1, 0.3, - 0.2, 0.9 ] };

const field = ( name, value ) => [ 'set', { field: name, value } ];

const drag = ( event, ...points ) => [
	[ 'down', { ...event, x: points[ 0 ][ 0 ], y: points[ 0 ][ 1 ] } ],
	...points.slice( 1 ).map( ( [ x, y ] ) => [ 'move', { ...event, x, y } ] ),
	[ 'up', { ...event, x: points.at( - 1 )[ 0 ], y: points.at( - 1 )[ 1 ] } ]
];
const left = { button: 'left' };
const right = { button: 'right' };
const middle = { button: 'middle' };

const methods = [
	[ 'call', { method: 'rotateLeft', args: [ 0.4 ] } ],
	[ 'render' ],
	[ 'call', { method: 'rotateUp', args: [ - 0.3 ] } ],
	[ 'render' ],
	[ 'call', { method: 'pan', args: [ 60, - 25 ] } ],
	[ 'render' ],
	[ 'call', { method: 'dollyIn', args: [ 0.8 ] } ],
	[ 'call', { method: 'dollyOut', args: [ 0.5 ] } ],
	[ 'render' ],
	field( 'screenSpacePanning', false ),
	[ 'call', { method: 'pan', args: [ - 40, 70 ] } ]
];

const finger = ( id, x, y ) => ( { type: 'touch', id, x, y } );
const oneFinger = drag( finger( 1 ), [ 400, 250 ], [ 430, 220 ], [ 480, 300 ] );
const twoFingers = [
	[ 'down', finger( 1, 300, 200 ) ],
	[ 'move', finger( 1, 320, 210 ) ],
	[ 'down', finger( 2, 500, 320 ) ],
	[ 'move', finger( 2, 560, 360 ) ],
	[ 'render' ],
	[ 'move', finger( 1, 280, 150 ) ],
	[ 'render' ],
	// The finger left goes on alone.
	[ 'up', finger( 2, 560, 360 ) ],
	[ 'move', finger( 1, 300, 190 ) ],
	// A third ends the gesture, and lifting it does not bring it back.
	[ 'down', finger( 2, 500, 320 ) ],
	[ 'down', finger( 3, 100, 100 ) ],
	[ 'move', finger( 3, 140, 130 ) ],
	[ 'up', finger( 3, 140, 130 ) ],
	[ 'move', finger( 2, 540, 300 ) ],
	[ 'cancel', finger( 1, 300, 190 ) ],
	[ 'move', finger( 2, 560, 320 ) ],
	[ 'up', finger( 2, 560, 320 ) ],
	[ 'update' ]
];

const randomTouch = ( seed ) => randomSteps( { seed, count: 120, type: 'touch', pointers: 3, others: [
	render, update,
	set( 'touches.TWO', 'DOLLY_PAN', 'DOLLY_ROTATE', 'ROTATE', null ), set( 'touches.ONE', 'PAN', 'ROTATE', 'DOLLY_PAN', null ),
	set( 'enableZoom', true, true, false ), set( 'enablePan', true, true, false ), set( 'enableRotate', true, true, false ),
	set( 'enableDamping', true, false ), set( 'zoomToCursor', true, false )
] } );
const randomMouse = ( seed ) => randomSteps( { seed, count: 120, others: [
	wheel, render, update,
	set( 'enableDamping', true, false ), set( 'zoomToCursor', true, false ), set( 'screenSpacePanning', true, false )
] } );

export const scenarios = {

	mouse_events: { steps: [
		...drag( left, [ 400, 250 ], [ 410, 260 ], [ 410, 260 ] ),
		...drag( middle, [ 400, 250 ], [ 400, 290 ] ),
		...drag( right, [ 400, 250 ] ),
		...drag( { button: 'other' }, [ 400, 250 ], [ 440, 260 ] ),
		[ 'wheel', { x: 400, y: 250, dy: - 120 } ],
		[ 'wheel', { x: 400, y: 250, dy: 0 } ],
		[ 'keydown', { code: 'ArrowUp' } ],
		[ 'keydown', { code: 'ArrowLeft', shift: true } ],
		field( 'enableRotate', false ),
		...drag( left, [ 400, 250 ], [ 410, 260 ] ),
		field( 'enabled', false ),
		...drag( right, [ 400, 250 ], [ 410, 260 ] ),
		[ 'wheel', { x: 400, y: 250, dy: - 120 } ],
		[ 'update' ]
	] },

	// A second button, and a pen beside the mouse.
	two_pointers: { steps: [
		[ 'down', { ...left, x: 400, y: 250 } ],
		[ 'down', { ...right, x: 400, y: 250 } ],
		[ 'move', { ...left, x: 420, y: 260 } ],
		[ 'down', { type: 'pen', id: 2, ...right, x: 300, y: 200 } ],
		[ 'move', { type: 'pen', id: 2, ...right, x: 330, y: 210 } ]
	] },

	disabled_during_a_drag: { steps: [
		[ 'down', { ...left, x: 400, y: 250 } ],
		field( 'enabled', false ),
		[ 'move', { ...left, x: 420, y: 260 } ],
		[ 'up', { ...left, x: 420, y: 260 } ],
		field( 'enabled', true ),
		[ 'move', { ...left, x: 460, y: 260 } ]
	] },

	reset_events: { steps: [
		[ 'call', { method: 'saveState' } ],
		...drag( left, [ 400, 250 ], [ 480, 210 ] ),
		[ 'call', { method: 'reset' } ],
		[ 'call', { method: 'reset' } ]
	] },

	one_finger: { steps: oneFinger },
	one_finger_pan: { steps: [ field( 'touches.ONE', 'PAN' ), ...oneFinger ] },
	one_finger_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: [ ...oneFinger, field( 'touches.ONE', 'PAN' ), ...oneFinger ] },
	two_fingers: { steps: twoFingers },
	two_fingers_rotate: { steps: [ field( 'touches.TWO', 'DOLLY_ROTATE' ), ...twoFingers ] },
	two_fingers_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: twoFingers },
	two_fingers_damped: { steps: [ field( 'enableDamping', true ), ...twoFingers, [ 'update' ], [ 'update' ] ] },
	two_fingers_zoom_to_cursor: { steps: [ field( 'zoomToCursor', true ), field( 'zoomSpeed', 1.5 ), ...twoFingers ] },
	two_fingers_only_dolly: { steps: [ field( 'enablePan', false ), ...twoFingers ] },
	two_fingers_neither: { steps: [ field( 'enablePan', false ), field( 'enableZoom', false ), ...twoFingers ] },

	methods: { steps: methods },
	methods_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: methods },
	methods_damped: { steps: [ field( 'enableDamping', true ), ...methods, [ 'update' ], [ 'update' ], [ 'update' ] ] },

	cursor: { steps: [
		...drag( left, [ 400, 250 ], [ 410, 260 ] ),
		field( 'cursorStyle', 'grab' ),
		...drag( left, [ 400, 250 ], [ 410, 260 ] ),
		field( 'enableRotate', false ),
		[ 'down', { x: 10, y: 10 } ],
		field( 'cursorStyle', '' ),
		[ 'up', { x: 10, y: 10 } ]
	] },

	parent: { setup: { camera: { parent: PARENT } }, steps: [
		...drag( left, [ 400, 250 ], [ 480, 210 ] ),
		[ 'render' ],
		...drag( right, [ 400, 250 ], [ 430, 300 ] ),
		[ 'render' ],
		...twoFingers,
		field( 'zoomToCursor', true ),
		[ 'wheel', { x: 200, y: 100, dy: - 120 } ],
		[ 'render' ],
		[ 'wheel', { x: 600, y: 400, dy: 240 } ],
		[ 'update' ]
	] },

	random_mouse: { steps: randomMouse( 11 ) },
	random_mouse_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: randomMouse( 13 ) },
	random_touch: { steps: randomTouch( 12 ) },
	random_touch_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: randomTouch( 14 ) }

};
