import { frame, randomSteps, render, set, wheel } from './random.mjs';

const CAMERA = { position: [ 0, 1.5, 8 ], lookAt: [ 0, 0.5, 0 ] };
const ORTHOGRAPHIC = { type: 'orthographic', position: [ 1, 2, 8 ], zoom: 1.5 };

// Over a box, and over nothing.
const BOX = { x: 285, y: 285 };
const NOTHING = { x: 60, y: 40 };

const field = ( name, value ) => [ 'set', { field: name, value } ];
const wait = ( ms ) => [ 'wait', { ms } ];
const frames = ( count, ms = 16 ) => Array( count ).fill( [ 'wait', { ms, frame: true } ] );

// A drag of `moves`, 10 ms apart, released `pause` ms after the last.
const drag = ( event = {}, moves = [ [ 430, 270 ], [ 480, 300 ], [ 380, 180 ] ], pause = 5 ) => [
	[ 'down', { ...event, x: 400, y: 250 } ],
	...moves.flatMap( ( [ x, y ] ) => [ wait( 10 ), [ 'move', { ...event, x, y } ] ] ),
	wait( pause ),
	[ 'up', { ...event, x: moves.at( - 1 )[ 0 ], y: moves.at( - 1 )[ 1 ] } ]
];
const click = ( at, event = {}, held = 40 ) => [ [ 'down', { ...event, ...at } ], wait( held ), [ 'up', { ...event, ...at } ] ];
const doubleClick = ( at, event ) => [ ...click( at, event ), wait( 100 ), ...click( at, event ) ];

const middle = { button: 'middle' };
const right = { button: 'right' };
const everyDrag = [
	...drag(), ...frames( 3 ), ...drag( right ), [ 'render' ], ...drag( middle ), ...drag( { ...middle, shift: true } ),
	...drag( { ctrl: true } ), ...drag( { meta: true } ), ...drag( { shift: true }, undefined, 200 ), ...drag( { button: 'other' } )
];

const finger = ( id, x, y ) => ( { id, type: 'touch', x, y } );
const twoFingers = [
	[ 'down', finger( 1, 300, 250 ) ], [ 'down', finger( 2, 500, 250 ) ],
	[ 'move', finger( 1, 280, 230 ) ], [ 'move', finger( 2, 540, 290 ) ], [ 'render' ],
	[ 'move', finger( 1, 330, 200 ) ], [ 'move', finger( 2, 335, 203 ) ]
];
const everyTouch = [
	...drag( { type: 'touch' } ), ...frames( 2 ),
	...twoFingers,
	[ 'up', finger( 2, 335, 203 ) ],
	// The finger left: not far enough to rotate, and then far enough.
	[ 'move', finger( 1, 340, 210 ) ], [ 'move', finger( 1, 400, 260 ) ], [ 'move', finger( 1, 420, 280 ) ],
	wait( 200 ), [ 'up', finger( 1, 420, 280 ) ],
	...twoFingers,
	[ 'down', finger( 3, 400, 400 ) ],
	[ 'move', finger( 3, 400, 340 ) ], [ 'move', finger( 1, 330, 260 ) ], [ 'down', finger( 4, 100, 100 ) ], [ 'move', finger( 4, 100, 160 ) ],
	[ 'up', finger( 4, 100, 160 ) ], [ 'up', finger( 1, 330, 260 ) ], [ 'move', finger( 3, 400, 300 ) ], [ 'up', finger( 2, 335, 203 ) ], [ 'up', finger( 3, 400, 300 ) ]
];

const wheels = [
	[ 'wheel', { dy: 125 } ], [ 'wheel', { dy: - 300 } ], [ 'wheel', { dy: 0 } ], [ 'render' ],
	[ 'wheel', { dy: 60, shift: true } ], [ 'wheel', { dy: - 125, shift: true } ],
	[ 'wheel', { dy: 0, dx: 200, shift: true } ], [ 'wheel', { dy: 0, dx: - 90, shift: true } ], [ 'wheel', { dy: 0, shift: true } ],
	[ 'wheel', { dy: 125, ctrl: true } ],
	field( 'cursorZoom', true ), [ 'wheel', { x: 200, y: 120, dy: - 250 } ], [ 'wheel', { x: 600, y: 400, dy: 125 } ],
	field( 'enablePan', false ), [ 'wheel', { x: 200, y: 120, dy: - 250 } ],
	field( 'enableZoom', false ), [ 'wheel', { dy: 125 } ]
];

const STATE = {
	arcballState: {
		cameraFar: 150, cameraFov: 38, cameraMatrix: { elements: [ 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 2, 9, 1 ] }, cameraNear: 0.5,
		cameraUp: { x: 0, y: 1, z: 0 }, cameraZoom: 1.25, gizmoMatrix: { elements: [ 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0.5, 1, 0, 1 ] }, target: [ 0.5, 1, 0 ]
	}
};
const states = [
	...drag( right ), [ 'render' ], [ 'call', { method: 'copyState' } ], [ 'call', { method: 'reset' } ],
	...drag( {}, undefined, 200 ), [ 'call', { method: 'saveState' } ], ...drag( middle ), [ 'call', { method: 'reset' } ],
	[ 'restore', { state: STATE } ], ...drag( right ), [ 'restore', { state: {} } ], [ 'call', { method: 'reset' } ],
	[ 'setcamera' ], ...drag( {}, undefined, 200 ), [ 'call', { method: 'reset' } ]
];

const random = ( options ) => randomSteps( { others: [ wheel, render, frame, frame ], count: 160, ...options } );

export const scenarios = {

	drags: { setup: { camera: CAMERA }, steps: everyDrag },
	drags_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: everyDrag },
	drags_without_a_scene: { setup: { camera: CAMERA, scene: false }, steps: [ field( 'enableGrid', true ), ...drag( right ), ...doubleClick( BOX ) ] },

	touch: { setup: { camera: CAMERA }, steps: everyTouch },
	touch_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: everyTouch },
	touch_only_rotate: { setup: { camera: CAMERA }, steps: [ field( 'enablePan', false ), field( 'enableZoom', false ), ...everyTouch ] },
	touch_no_pan: { setup: { camera: CAMERA }, steps: [ field( 'enablePan', false ), ...everyTouch ] },
	touch_no_rotate: { setup: { camera: CAMERA }, steps: [ field( 'enableRotate', false ), ...everyTouch ] },
	touch_cancelled: { setup: { camera: CAMERA }, steps: [ ...twoFingers, [ 'cancel', finger( 2, 335, 203 ) ], [ 'move', finger( 1, 200, 200 ) ], [ 'up', finger( 1, 200, 200 ) ], ...drag( { type: 'touch' } ) ] },

	wheel: { setup: { camera: CAMERA }, steps: wheels },
	wheel_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: wheels },

	inertia: { setup: { camera: CAMERA }, steps: [
		...drag(), ...frames( 40 ),
		field( 'wMax', 3 ), field( 'dampingFactor', 8 ), ...drag(), ...frames( 30 ),
		// Interrupted, by a pan and by a rotation.
		...drag(), ...frames( 3 ), ...drag( right ), ...frames( 2 ),
		...drag(), ...frames( 3 ), ...drag(), ...frames( 2 ), ...drag( middle ),
		field( 'enableAnimations', false ), ...drag(), ...frames( 2 )
	] },

	modifier_changes: { setup: { camera: CAMERA }, steps: [
		field( 'enableGrid', true ),
		[ 'down', { x: 400, y: 250 } ], [ 'move', { x: 420, y: 260 } ],
		[ 'move', { x: 430, y: 270, ctrl: true } ], [ 'move', { x: 450, y: 290, ctrl: true } ],
		[ 'move', { x: 460, y: 300 } ], [ 'move', { x: 470, y: 280 } ], wait( 300 ), [ 'up', { x: 470, y: 280 } ],
		[ 'down', { ...middle, x: 400, y: 250 } ], [ 'move', { ...middle, x: 400, y: 280 } ],
		[ 'move', { ...middle, x: 400, y: 290, shift: true } ], [ 'move', { ...middle, x: 400, y: 240, shift: true } ],
		[ 'move', { ...middle, x: 400, y: 230 } ], [ 'move', { ...middle, x: 400, y: 200 } ], [ 'up', { ...middle, x: 400, y: 200 } ]
	] },

	focus: { setup: { camera: CAMERA }, steps: [
		...doubleClick( BOX ), ...frames( 5, 90 ), ...frames( 2, 90 ), ...frames( 1 ),
		...drag( {}, undefined, 200 ), [ 'render' ],
		// Interrupted.
		...doubleClick( { x: 400, y: 250 } ), ...frames( 2, 90 ), ...drag( right ), ...frames( 2 ),
		...doubleClick( NOTHING ), ...frames( 1 ),
		field( 'enableAnimations', false ), [ 'render' ], ...doubleClick( { x: 400, y: 250 } ),
		field( 'enableFocus', false ), ...doubleClick( { x: 400, y: 250 } )
	] },
	focus_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: [ [ 'render' ], ...doubleClick( { x: 330, y: 300 } ), ...frames( 8, 90 ), ...drag( right ) ] },
	focus_by_touch: { setup: { camera: CAMERA }, steps: [ ...doubleClick( BOX, { type: 'touch' } ), ...frames( 8, 90 ) ] },
	not_double_clicks: { setup: { camera: CAMERA }, steps: [
		...click( BOX ), wait( 400 ), ...click( BOX ), wait( 1000 ),
		...click( BOX ), wait( 50 ), ...click( { x: 330, y: 285 } ), wait( 1000 ),
		...click( BOX ), ...click( BOX, {}, 260 ), wait( 1000 ),
		...click( BOX, right ), ...click( BOX ), wait( 1000 ),
		...drag( {}, [ [ 420, 250 ], [ 440, 250 ], [ 400, 250 ] ], 200 ), ...click( BOX ), wait( 50 ), ...click( BOX )
	] },

	grid: { setup: { camera: CAMERA }, steps: [
		field( 'enableGrid', true ), ...drag( right ),
		[ 'down', { ...right, x: 400, y: 250 } ], [ 'wheel', { dy: - 125 } ], [ 'up', { ...right, x: 400, y: 250 } ],
		[ 'down', { ...right, x: 400, y: 250 } ], [ 'call', { method: 'disposeGrid' } ], [ 'up', { ...right, x: 400, y: 250 } ]
	] },
	grid_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: [ field( 'enableGrid', true ), ...drag( right ) ] },

	limits: { setup: { camera: CAMERA }, steps: [
		field( 'minDistance', 6 ), field( 'maxDistance', 9 ), ...drag( middle ), [ 'wheel', { dy: 900 } ], [ 'wheel', { dy: - 1900 } ],
		field( 'minFov', 40 ), field( 'maxFov', 50 ), [ 'wheel', { dy: 900, dx: 900, shift: true } ], [ 'wheel', { dy: 900, dx: - 900, shift: true } ],
		field( 'maxDistance', 5 ), field( 'minDistance', 3 ), [ 'update' ], field( 'minFov', 60 ), field( 'maxFov', 70 ), [ 'update' ]
	] },
	limits_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: [
		field( 'minZoom', 1 ), field( 'maxZoom', 2 ), [ 'wheel', { dy: 900 } ], [ 'wheel', { dy: - 1900 } ], field( 'maxZoom', 1.2 ), [ 'update' ]
	] },

	target_and_sizes: { setup: { camera: CAMERA }, steps: [
		field( 'target', [ 1, 0.5, - 1 ] ), [ 'update' ], ...drag( right ), [ 'update' ], [ 'update' ],
		[ 'call', { method: 'setTbRadius', args: [ 0.4 ] } ], ...drag(), ...frames( 2 ),
		[ 'resize', { width: 500, height: 700 } ], ...drag( {}, undefined, 200 ),
		[ 'call', { method: 'setGizmosVisible', args: [ false ] } ], [ 'call', { method: 'activateGizmos', args: [ true ] } ], [ 'call', { method: 'activateGizmos', args: [ false ] } ]
	] },
	near_far: { setup: { camera: CAMERA }, steps: [ field( 'adjustNearFar', true ), [ 'render' ], [ 'wheel', { dy: - 300 } ], [ 'wheel', { dy: 500 } ], ...drag( middle ), field( 'adjustNearFar', false ), [ 'wheel', { dy: 125 } ] ] },

	states: { setup: { camera: CAMERA }, steps: states },
	states_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: states },
	zoomed: { setup: { camera: { ...CAMERA, zoom: 1.6 } }, steps: [ ...everyDrag, ...everyTouch, [ 'call', { method: 'reset' } ] ] },

	mouse_actions: { setup: { camera: CAMERA }, steps: [
		[ 'mouseaction', { operation: 'PAN', mouse: 'left' } ], ...drag(),
		[ 'mouseaction', { operation: 'ROTATE', mouse: 'right', key: 'SHIFT' } ], ...drag( { ...right, shift: true }, undefined, 200 ), ...drag( right ),
		[ 'mouseaction', { operation: 'PAN', mouse: 'WHEEL' } ], [ 'mouseaction', { operation: 'PAN', mouse: 'other' } ],
		[ 'mouseaction', { operation: 'FOV', mouse: 'WHEEL' } ], [ 'wheel', { dy: 125 } ],
		[ 'mouseaction', { operation: null, mouse: 'WHEEL' } ], [ 'mouseaction', { operation: null, mouse: 'WHEEL' } ], [ 'wheel', { dy: 125 } ],
		[ 'mouseaction', { operation: null, mouse: 'left' } ], ...drag()
	] },

	disabled: { setup: { camera: CAMERA }, steps: [
		field( 'enabled', false ), ...drag(), [ 'wheel', { dy: 125 } ], ...twoFingers, [ 'up', finger( 1, 330, 200 ) ], [ 'up', finger( 2, 335, 203 ) ], field( 'enabled', true ),
		field( 'enableRotate', false ), ...drag(), field( 'enablePan', false ), ...drag( right ), field( 'enableZoom', false ), ...drag( middle ), ...drag( { ...middle, shift: true } )
	] },
	disconnected: { setup: { camera: CAMERA }, steps: [ [ 'disconnect' ], ...drag(), [ 'wheel', { dy: 125 } ], [ 'connect', { width: 400, height: 250 } ], ...drag( {}, [ [ 200, 100 ], [ 150, 120 ] ], 200 ) ] },
	disposed: { setup: { camera: CAMERA }, steps: [ field( 'enableGrid', true ), ...drag(), ...frames( 1 ), [ 'call', { method: 'dispose' } ], ...frames( 2 ), ...drag() ] },

	random_mouse: { setup: { camera: CAMERA }, steps: random( { seed: 51 } ) },
	random_mouse_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: random( { seed: 52 } ) },
	random_touch: { setup: { camera: CAMERA }, steps: random( { seed: 53, type: 'touch', pointers: 3 } ) },
	random_touch_orthographic: { setup: { camera: ORTHOGRAPHIC }, steps: random( { seed: 54, type: 'touch', pointers: 3 } ) },
	random_settings: { setup: { camera: CAMERA }, steps: random( { seed: 55, type: 'touch', pointers: 2, others: [
		wheel, frame, render, set( 'enableRotate', true, false ), set( 'enablePan', true, false ), set( 'enableZoom', true, false ), set( 'enableGrid', true, false )
	] } ) }

};
