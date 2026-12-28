import { randomSteps, render, set, update, wheel } from './random.mjs';

const ORTHOGRAPHIC = { type: 'orthographic', zoom: 1.5 };

const pan = [
	[ 'down', { x: 400, y: 250 } ],
	[ 'move', { x: 430, y: 300 } ],
	[ 'render' ],
	[ 'move', { x: 520, y: 330 } ],
	[ 'render' ],
	// Above the horizon: the ray misses the ground.
	[ 'move', { x: 520, y: - 900 } ],
	[ 'move', { x: 300, y: 260 } ],
	[ 'up', { x: 300, y: 260 } ],
	[ 'update' ]
];

export const scenarios = {

	pan: { steps: pan },
	pan_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: pan },
	pan_damped: { steps: [ [ 'set', { field: 'enableDamping', value: true } ], ...pan, [ 'update' ], [ 'update' ] ] },
	pan_screen_space: { steps: [ [ 'set', { field: 'screenSpacePanning', value: true } ], ...pan ] },
	pan_z_up: { setup: { camera: { up: [ 0, 0, 1 ] } }, steps: pan },

	// A press above the horizon keeps the last drag's ground point.
	press_off_the_ground: { steps: [
		...pan,
		[ 'down', { x: 400, y: - 900 } ],
		[ 'move', { x: 400, y: 300 } ],
		[ 'up', { x: 400, y: 300 } ]
	] },

	other_buttons: { steps: [
		[ 'down', { button: 'right', x: 400, y: 250 } ],
		[ 'move', { button: 'right', x: 460, y: 220 } ],
		[ 'up', { button: 'right', x: 460, y: 220 } ],
		[ 'down', { button: 'middle', x: 400, y: 250 } ],
		[ 'move', { button: 'middle', x: 400, y: 290 } ],
		[ 'up', { button: 'middle', x: 400, y: 290 } ],
		[ 'down', { shift: true, x: 400, y: 250 } ],
		[ 'move', { shift: true, x: 460, y: 220 } ],
		[ 'up', { x: 460, y: 220 } ],
		[ 'keydown', { code: 'ArrowUp' } ],
		[ 'keydown', { code: 'ArrowLeft', shift: true } ],
		[ 'disconnect' ],
		[ 'keydown', { code: 'ArrowUp' } ],
		[ 'down', { x: 400, y: 250 } ],
		[ 'move', { x: 430, y: 300 } ]
	] },

	touch: { steps: [
		[ 'down', { type: 'touch', x: 300, y: 200 } ],
		[ 'move', { type: 'touch', x: 340, y: 240 } ],
		[ 'down', { type: 'touch', id: 2, x: 500, y: 300 } ],
		[ 'move', { type: 'touch', id: 2, x: 540, y: 250 } ],
		[ 'up', { type: 'touch', x: 340, y: 240 } ],
		[ 'move', { type: 'touch', id: 2, x: 500, y: 250 } ],
		[ 'up', { type: 'touch', id: 2, x: 500, y: 250 } ]
	] },

	random_mouse: { steps: randomSteps( { seed: 21, count: 80, others: [
		wheel, render, update, set( 'enableDamping', true, false ), set( 'screenSpacePanning', true, false )
	] } ) }

};
