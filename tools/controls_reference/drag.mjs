import { random } from './random.mjs';

const CAMERA = { position: [ 0, 1.5, 8 ], lookAt: [ 0, 0.5, 0 ] };
const ORTHOGRAPHIC = { type: 'orthographic', position: [ 1, 2, 8 ], lookAt: [ 0, 0.5, 0 ] };

// Over box `a`, over the boxes in the groups, and over nothing.
const A = { x: 285, y: 285 };
const GROUPED = { x: 540, y: 220 };
const NOTHING = { x: 60, y: 40 };

const drag = ( from, event = {} ) => [
	[ 'down', { ...event, ...from } ],
	[ 'move', { ...event, x: from.x + 40, y: from.y - 30 } ],
	[ 'render' ],
	[ 'move', { ...event, x: from.x + 90, y: from.y + 25 } ],
	[ 'render' ],
	[ 'up', { ...event, x: from.x + 90, y: from.y + 25 } ]
];

const touch = { type: 'touch' };

// Drags from random points around the objects, with moves between them.
const next = random( 41 );
const near = ( value, range ) => value + Math.round( ( next() - 0.5 ) * range );
const wander = Array.from( { length: 24 }, () => {

	const from = next() < 0.4 ? A : GROUPED;
	const button = next() < 0.6 ? 'left' : 'right';
	const steps = [ [ 'move', { x: near( from.x, 200 ), y: near( from.y, 200 ) } ] ];
	let [ x, y ] = [ near( from.x, 60 ), near( from.y, 60 ) ];
	steps.push( [ 'down', { button, x, y } ] );
	for ( let i = 0; i < 2; i ++ ) {

		x = near( x, 60 );
		y = near( y, 60 );
		steps.push( [ 'move', { button, x, y } ] );
		if ( next() < 0.7 ) steps.push( [ 'render' ] );

	}

	return [ ...steps, [ 'up', { button, x, y } ] ];

} ).flat();

export const scenarios = {

	pan: { setup: { camera: CAMERA }, steps: [ ...drag( A ), ...drag( GROUPED ), ...drag( NOTHING ), ...drag( A, { button: 'middle' } ) ] },
	pan_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: [ ...drag( A ), ...drag( GROUPED ) ] },
	rotate: { setup: { camera: CAMERA }, steps: [
		...drag( A, { button: 'right' } ),
		[ 'set', { field: 'rotateSpeed', value: 2.5 } ],
		...drag( GROUPED, { button: 'right' } )
	] },

	hover: { setup: { camera: CAMERA }, steps: [
		[ 'move', NOTHING ], [ 'move', A ], [ 'move', { ...A, x: 290 } ], [ 'move', GROUPED ], [ 'move', NOTHING ],
		[ 'move', { ...A, type: 'pen' } ], [ 'move', { ...NOTHING, ...touch } ], ...drag( A )
	] },

	touch: { setup: { camera: CAMERA }, steps: [
		...drag( A, touch ),
		[ 'set', { field: 'touches.ONE', value: 'ROTATE' } ], ...drag( GROUPED, touch ),
		[ 'set', { field: 'touches.ONE', value: 'DOLLY_PAN' } ], ...drag( GROUPED, touch ),
		[ 'set', { field: 'touches.ONE', value: 'DOLLY_ROTATE' } ], ...drag( GROUPED, touch )
	] },

	buttons: { setup: { camera: CAMERA }, steps: [
		[ 'set', { field: 'mouseButtons.LEFT', value: 'DOLLY' } ], ...drag( A ),
		[ 'set', { field: 'mouseButtons.LEFT', value: null } ], ...drag( GROUPED ), ...drag( GROUPED, { button: 'other' } )
	] },

	transform_group: { setup: { camera: CAMERA, objects: [ 'outer' ] }, steps: [
		[ 'set', { field: 'transformGroup', value: true } ],
		...drag( GROUPED ), ...drag( { x: 560, y: 235 }, { button: 'right' } )
	] },

	not_recursive: { setup: { camera: CAMERA, objects: [ 'a', 'outer', 'b' ] }, steps: [
		[ 'set', { field: 'recursive', value: false } ], ...drag( GROUPED ), [ 'move', A ]
	] },

	disabled_and_disconnected: { setup: { camera: CAMERA }, steps: [
		[ 'move', A ],
		[ 'down', A ],
		[ 'set', { field: 'enabled', value: false } ],
		[ 'move', GROUPED ], [ 'up', GROUPED ],
		[ 'set', { field: 'enabled', value: true } ],
		[ 'move', { x: 330, y: 260 } ],
		[ 'disconnect' ],
		[ 'move', GROUPED ], [ 'up', GROUPED ],
		// Still held.
		[ 'connect', { width: 400, height: 250 } ],
		[ 'move', { x: 150, y: 100 } ], [ 'up', { x: 150, y: 100 } ]
	] },

	random: { setup: { camera: CAMERA }, steps: wander }

};
