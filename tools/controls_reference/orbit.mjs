// What `tools/orbit_controls_reference.mjs` does not cover: the public
// methods, the cursor, connect / disconnect, and a camera with a parent.

import { randomSteps, render, set, update, wheel } from './random.mjs';

const ORTHOGRAPHIC = { type: 'orthographic', zoom: 1.5 };
const PARENT = { position: [ 1, - 2, 0.5 ], quaternion: [ 0.1, 0.3, - 0.2, 0.9 ] };

const drag = ( button, ...points ) => [
	[ 'down', { button, x: points[ 0 ][ 0 ], y: points[ 0 ][ 1 ] } ],
	...points.slice( 1 ).map( ( [ x, y ] ) => [ 'move', { button, x, y } ] ),
	[ 'up', { button, x: points.at( - 1 )[ 0 ], y: points.at( - 1 )[ 1 ] } ]
];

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
	[ 'set', { field: 'screenSpacePanning', value: false } ],
	[ 'call', { method: 'pan', args: [ - 40, 70 ] } ]
];

export const scenarios = {

	methods: { steps: methods },
	methods_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: methods },
	methods_damped: { steps: [
		[ 'set', { field: 'enableDamping', value: true } ],
		...methods,
		[ 'update' ], [ 'update' ], [ 'update' ]
	] },

	// `_quat` is built once: the axis stays the constructor's.
	up_changed_after_construction: { steps: [
		[ 'camera', { field: 'up', value: [ 0, 0, 1 ] } ],
		...drag( 'left', [ 400, 250 ], [ 480, 210 ] ),
		[ 'render' ],
		...drag( 'right', [ 400, 250 ], [ 430, 300 ] ),
		[ 'update' ]
	] },

	cursor: { steps: [
		...drag( 'left', [ 400, 250 ], [ 410, 260 ] ),
		[ 'set', { field: 'cursorStyle', value: 'grab' } ],
		...drag( 'left', [ 400, 250 ], [ 410, 260 ] ),
		[ 'set', { field: 'enableRotate', value: false } ],
		[ 'down', { x: 10, y: 10 } ],
		[ 'set', { field: 'cursorStyle', value: 'auto' } ],
		[ 'up', { x: 10, y: 10 } ],
		[ 'set', { field: 'cursorStyle', value: 'grab' } ],
		[ 'disconnect' ],
		[ 'connect', { width: 800, height: 500 } ],
		[ 'down', { x: 10, y: 10 } ],
		[ 'up', { x: 10, y: 10 } ]
	] },

	disconnect: { steps: [
		[ 'down', { x: 400, y: 250 } ],
		[ 'move', { x: 420, y: 260 } ],
		[ 'disconnect' ],
		[ 'move', { x: 500, y: 300 } ],
		[ 'up', { x: 500, y: 300 } ],
		[ 'wheel', { x: 400, y: 250, dy: - 120 } ],
		[ 'down', { x: 400, y: 250 } ],
		[ 'update' ],
		[ 'connect', { width: 400, height: 250 } ],
		[ 'move', { x: 100, y: 100 } ],
		...drag( 'left', [ 200, 125 ], [ 220, 130 ] ),
		[ 'wheel', { x: 200, y: 125, dy: - 120 } ],
		[ 'update' ]
	] },

	parent: { setup: { camera: { parent: PARENT } }, steps: [
		...drag( 'left', [ 400, 250 ], [ 480, 210 ] ),
		[ 'render' ],
		...drag( 'right', [ 400, 250 ], [ 430, 300 ] ),
		[ 'render' ],
		[ 'set', { field: 'zoomToCursor', value: true } ],
		[ 'wheel', { x: 200, y: 100, dy: - 120 } ],
		[ 'render' ],
		[ 'wheel', { x: 600, y: 400, dy: 240 } ],
		[ 'update' ]
	] },

	random_mouse: { steps: randomSteps( { seed: 11, count: 70, others: [
		wheel, render, update, set( 'enableDamping', true, false ), set( 'zoomToCursor', true, false ), set( 'screenSpacePanning', true, false )
	] } ) },
	random_touch: { steps: randomSteps( { seed: 12, count: 70, type: 'touch', pointers: 3, others: [
		render, update, set( 'touches.TWO', 'DOLLY_PAN', 'DOLLY_ROTATE' ), set( 'touches.ONE', 'PAN', 'ROTATE' )
	] } ) }

};
