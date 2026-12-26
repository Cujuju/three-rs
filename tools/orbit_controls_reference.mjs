// Runs three.js' own `OrbitControls` under node and prints what it does to a
// camera, so that `tests/addons_orbit_controls.rs` can assert the Rust port
// does the same thing to the same inputs.
//
//   node tools/orbit_controls_reference.mjs <three.js checkout>
//
// It prints one JSON object: `{ "<scenario>": [ step, step, … ] }`, where each
// step is the camera's position and quaternion, the controls' target, distance,
// polar and azimuthal angles, what `update()` returned, and the `start` /
// `change` / `end` events dispatched since the previous step.
//
// # No DOM
//
// `OrbitControls` mixes DOM listeners into the class, and node has no DOM. Two
// things make it run anyway:
//
//   * `new OrbitControls( camera, null )` skips `connect()`, so no listener is
//     ever registered. `domElement` is then set to the stub below, because the
//     handlers read `clientWidth` / `clientHeight` / `getBoundingClientRect()`
//     off it — nothing else.
//   * the handlers are invoked through the bound `_onPointerDown`,
//     `_onPointerMove`, `_onPointerUp`, `_onMouseWheel` and `_onKeyDown` the
//     constructor puts on the instance, with plain objects carrying the fields
//     they read. That is the same seam the Rust port exposes as `pointer_down`,
//     `pointer_move`, `pointer_up`, `wheel` and `key`.
//
// `OrbitControls.js` imports from the bare specifier `'three'`, which node
// cannot resolve out of a checkout, so the file is copied to a temporary one
// with that specifier rewritten to the checkout's own ES build. Nothing in the
// checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: orbit_controls_reference.mjs <three.js checkout>' );
	process.exit( 2 );

}

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

const source = fs
	.readFileSync( path.join( threeDir, 'examples/jsm/controls/OrbitControls.js' ), 'utf8' )
	.replace( /from 'three'/g, `from '${ buildUrl }'` );

const temporary = path.join(
	fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-orbit-' ) ),
	'OrbitControls.js'
);
fs.writeFileSync( temporary, source );

const { OrbitControls } = await import( pathToFileURL( temporary ).href );

// The element, reduced to the three properties the handlers read.
const ELEMENT_WIDTH = 800;
const ELEMENT_HEIGHT = 500;

function element() {

	return {
		clientWidth: ELEMENT_WIDTH,
		clientHeight: ELEMENT_HEIGHT,
		getBoundingClientRect: () => ( {
			left: 0,
			top: 0,
			width: ELEMENT_WIDTH,
			height: ELEMENT_HEIGHT
		} ),
		style: {},
		setPointerCapture: () => {},
		releasePointerCapture: () => {},
		getRootNode: () => ( { addEventListener: () => {}, removeEventListener: () => {} } ),
		ownerDocument: { addEventListener: () => {}, removeEventListener: () => {} },
		addEventListener: () => {},
		removeEventListener: () => {}
	};

}

// The camera every scenario starts from: the shape of a graded page's, with a
// position that is on none of the axes so a wrong column or a swapped sine
// shows up immediately.
function camera() {

	const camera = new THREE.PerspectiveCamera( 45, ELEMENT_WIDTH / ELEMENT_HEIGHT, 0.25, 200 );
	camera.position.set( 3, 4, 5 );
	camera.updateMatrixWorld();
	return camera;

}

function orthoCamera( left = - 8, right = 8, top = 5, bottom = - 5 ) {

	const camera = new THREE.OrthographicCamera( left, right, top, bottom, 0.1, 200 );
	camera.position.set( 3, 4, 5 );
	camera.updateMatrixWorld();
	return camera;

}

function controlsOn( camera ) {

	const controls = new OrbitControls( camera, null );
	controls.domElement = element();
	controls._recordedEvents = [];
	for ( const type of [ 'start', 'change', 'end' ] ) {

		controls.addEventListener( type, () => controls._recordedEvents.push( type ) );

	}

	return controls;

}

function record( controls, camera, changed ) {

	return {
		position: camera.position.toArray(),
		quaternion: camera.quaternion.toArray(),
		target: controls.target.toArray(),
		zoom: camera.zoom,
		distance: controls.getDistance(),
		polar: controls.getPolarAngle(),
		azimuth: controls.getAzimuthalAngle(),
		changed: changed === undefined ? null : changed,
		events: controls._recordedEvents.splice( 0 )
	};

}

function pointer( button, x, y, modifiers = {} ) {

	return {
		pointerId: 1,
		button,
		clientX: x,
		clientY: y,
		ctrlKey: false,
		metaKey: false,
		shiftKey: false,
		pointerType: 'mouse',
		preventDefault: () => {},
		...modifiers
	};

}

function touch( id, x, y ) {

	return {
		pointerId: id,
		button: 0,
		clientX: x,
		clientY: y,
		pageX: x,
		pageY: y,
		ctrlKey: false,
		metaKey: false,
		shiftKey: false,
		pointerType: 'touch',
		preventDefault: () => {}
	};

}

function wheel( x, y, deltaY, deltaMode = 0, ctrlKey = false ) {

	return {
		clientX: x,
		clientY: y,
		deltaY,
		deltaMode,
		ctrlKey,
		preventDefault: () => {}
	};

}

const scenarios = {};

// 1. A plain left drag: rotate, no damping.
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 0, 400, 250 ) );
	controls._onPointerMove( pointer( 0, 460, 220 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	controls._onPointerMove( pointer( 0, 500, 300 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	steps.push( record( controls, c, controls.update() ) );

	scenarios.rotate = steps;

}

// 2. The same drag with damping on, then several updates with no input: the
// spherical delta decays by ( 1 - dampingFactor ) a frame and the camera keeps
// coasting.
{

	const c = camera();
	const controls = controlsOn( c );
	controls.enableDamping = true;
	controls.dampingFactor = 0.1;
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 0, 400, 250 ) );
	controls._onPointerMove( pointer( 0, 470, 210 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	for ( let i = 0; i < 6; i ++ ) {

		const changed = controls.update();
		c.updateMatrixWorld();
		steps.push( record( controls, c, changed ) );

	}

	scenarios.rotate_damped = steps;

}

// 3. The wheel, against both distance clamps.
{

	const c = camera();
	const controls = controlsOn( c );
	controls.minDistance = 4;
	controls.maxDistance = 9;
	const steps = [ record( controls, c ) ];

	// In, well past the near clamp.
	for ( let i = 0; i < 8; i ++ ) {

		controls._onMouseWheel( wheel( 400, 250, - 120 ) );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	// Out, well past the far clamp.
	for ( let i = 0; i < 12; i ++ ) {

		controls._onMouseWheel( wheel( 400, 250, 120 ) );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	// And the two other deltaModes, plus a pinch.
	controls._onMouseWheel( wheel( 400, 250, - 3, 1 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onMouseWheel( wheel( 400, 250, - 1, 2 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onMouseWheel( wheel( 400, 250, - 10, 0, true ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	scenarios.wheel_dolly = steps;

}

// 4. A right drag: pan in screen space (the default).
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 2, 400, 250 ) );
	controls._onPointerMove( pointer( 2, 480, 190 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	controls._onPointerMove( pointer( 2, 420, 300 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	scenarios.pan_screen_space = steps;

}

// 5. The same drag with `screenSpacePanning = false`: up is the cross of the
// camera's up with its X column, not its own Y column.
{

	const c = camera();
	const controls = controlsOn( c );
	controls.screenSpacePanning = false;
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 2, 400, 250 ) );
	controls._onPointerMove( pointer( 2, 480, 190 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	controls._onPointerMove( pointer( 2, 420, 300 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	scenarios.pan_world_space = steps;

}

// 6. Auto-rotate, with and without a delta: `webgpu_mesh_batch` and
// `webgpu_postprocessing_ca` both turn the camera this way.
{

	const c = camera();
	const controls = controlsOn( c );
	controls.autoRotate = true;
	controls.autoRotateSpeed = 1.0;
	const steps = [ record( controls, c ) ];

	for ( let i = 0; i < 4; i ++ ) {

		const changed = controls.update();
		c.updateMatrixWorld();
		steps.push( record( controls, c, changed ) );

	}

	for ( let i = 0; i < 4; i ++ ) {

		const changed = controls.update( 1 / 60 );
		c.updateMatrixWorld();
		steps.push( record( controls, c, changed ) );

	}

	// A negative speed, as `webgpu_postprocessing_ca` sets.
	controls.autoRotateSpeed = - 0.1;
	for ( let i = 0; i < 2; i ++ ) {

		const changed = controls.update( 1 / 60 );
		c.updateMatrixWorld();
		steps.push( record( controls, c, changed ) );

	}

	scenarios.auto_rotate = steps;

}

// 7. The polar clamp `webgpu_materials_cubemap_mipmaps` and
// `webgpu_postprocessing_bloom` set, dragged hard into both ends.
{

	const c = camera();
	const controls = controlsOn( c );
	controls.minPolarAngle = Math.PI / 4;
	controls.maxPolarAngle = Math.PI / 1.5;
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 0, 400, 250 ) );
	for ( let i = 0; i < 5; i ++ ) {

		controls._onPointerMove( pointer( 0, 400, 250 - ( i + 1 ) * 120 ) );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	for ( let i = 0; i < 10; i ++ ) {

		controls._onPointerMove( pointer( 0, 400, - 600 + ( i + 1 ) * 120 ) );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	scenarios.polar_clamp = steps;

}

// 8. The azimuth clamp, which no graded page sets but `update()` implements in
// two branches — a normal interval and one that wraps.
{

	const c = camera();
	const controls = controlsOn( c );
	controls.minAzimuthAngle = - 0.3;
	controls.maxAzimuthAngle = 0.9;
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 0, 400, 250 ) );
	for ( let i = 0; i < 8; i ++ ) {

		controls._onPointerMove( pointer( 0, 400 + ( i + 1 ) * 140, 250 ) );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	scenarios.azimuth_clamp = steps;

}

// 9. The arrow keys: pan, and rotate with a modifier.
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	for ( const code of [ 'ArrowLeft', 'ArrowUp', 'ArrowRight', 'ArrowDown' ] ) {

		controls._onKeyDown( { code, ctrlKey: false, metaKey: false, shiftKey: false, preventDefault: () => {} } );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	for ( const code of [ 'ArrowLeft', 'ArrowUp', 'ArrowRight', 'ArrowDown' ] ) {

		controls._onKeyDown( { code, ctrlKey: false, metaKey: false, shiftKey: true, preventDefault: () => {} } );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	scenarios.keys = steps;

}

// 10. A left drag with a modifier, which the default mouse bindings turn into
// a pan, and a middle-button drag, which they turn into a dolly.
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 0, 400, 250, { shiftKey: true } ) );
	controls._onPointerMove( pointer( 0, 470, 300, { shiftKey: true } ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	controls._onPointerUp( pointer( 0, 470, 300, { shiftKey: true } ) );
	controls._onPointerDown( pointer( 1, 400, 250 ) );
	controls._onPointerMove( pointer( 1, 400, 340 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( pointer( 1, 400, 180 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	scenarios.modified_buttons = steps;

}

// 11. Zoom to the cursor: the camera moves down the pointer ray rather than
// towards the target, and the target is re-placed in front of it.
{

	const c = camera();
	const controls = controlsOn( c );
	controls.zoomToCursor = true;
	const steps = [ record( controls, c ) ];

	for ( const [ x, y ] of [ [ 200, 120 ], [ 650, 400 ], [ 400, 250 ] ] ) {

		controls._onMouseWheel( wheel( x, y, - 120 ) );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	scenarios.zoom_to_cursor = steps;

}

// 12. `saveState()` / `reset()`.
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	controls.saveState();

	controls._onPointerDown( pointer( 0, 400, 250 ) );
	controls._onPointerMove( pointer( 0, 520, 160 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	controls.reset();
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	scenarios.save_and_reset = steps;

}

// 13. `start`, `change` and `end` dispatch order across drags, wheel, keys,
// reset, disabled actions and damping.
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	// Idle move before any press.
	controls._onPointerMove( pointer( 0, 450, 220 ) );
	steps.push( record( controls, c ) );

	// Drag: start, change, zero-delta move (no change), wheel mid-drag (ignored), end.
	controls._onPointerDown( pointer( 0, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( pointer( 0, 460, 220 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( pointer( 0, 460, 220 ) );
	steps.push( record( controls, c ) );
	controls._onMouseWheel( wheel( 400, 250, - 120 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 0, 460, 220 ) );
	steps.push( record( controls, c ) );

	// Wheel: normal (start, change, end), clamped (start, end), disabled zoom (none).
	controls._onMouseWheel( wheel( 400, 250, - 120 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	controls.minDistance = controls.getDistance();
	controls._onMouseWheel( wheel( 400, 250, - 120 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls.minDistance = 0;

	controls.enableZoom = false;
	controls._onMouseWheel( wheel( 400, 250, - 120 ) );
	steps.push( record( controls, c ) );
	controls.enableZoom = true;

	// Keys: pan enabled (change), pan disabled (none).
	controls._onKeyDown( { code: 'ArrowLeft', ctrlKey: false, metaKey: false, shiftKey: false, preventDefault: () => {} } );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls.enablePan = false;
	controls._onKeyDown( { code: 'ArrowLeft', ctrlKey: false, metaKey: false, shiftKey: false, preventDefault: () => {} } );
	steps.push( record( controls, c ) );
	controls.enablePan = true;

	// Disabled rotate action: no start on down, end on up.
	controls.enableRotate = false;
	controls._onPointerDown( pointer( 0, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( pointer( 0, 440, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 0, 440, 250 ) );
	steps.push( record( controls, c ) );
	controls.enableRotate = true;

	// Unbound button (Other): no start on down, end on up.
	controls._onPointerDown( pointer( 3, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 3, 400, 250 ) );
	steps.push( record( controls, c ) );

	// reset() after movement dispatches change directly and via update(); a
	// second reset() at the saved state dispatches change once.
	controls.reset();
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls.reset();
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	// Disabled controls ignore down, wheel and key.
	controls.enabled = false;
	controls._onPointerDown( pointer( 0, 400, 250 ) );
	controls._onMouseWheel( wheel( 400, 250, - 120 ) );
	controls._onKeyDown( { code: 'ArrowLeft', ctrlKey: false, metaKey: false, shiftKey: false, preventDefault: () => {} } );
	steps.push( record( controls, c ) );
	controls.enabled = true;

	// Disabling mid-drag suppresses move, while pointer up still dispatches end.
	controls._onPointerDown( pointer( 0, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls.enabled = false;
	controls._onPointerMove( pointer( 0, 460, 220 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 0, 460, 220 ) );
	steps.push( record( controls, c ) );
	controls.enabled = true;

	// Damped drag: change continues on update() after end.
	controls.enableDamping = true;
	controls.dampingFactor = 0.2;
	controls._onPointerDown( pointer( 0, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( pointer( 0, 470, 210 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 0, 470, 210 ) );
	steps.push( record( controls, c ) );
	const coastChanged = controls.update();
	c.updateMatrixWorld();
	steps.push( record( controls, c, coastChanged ) );

	scenarios.events = steps;

}

// 14. One-finger touch rotate, enabled and disabled.
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( touch( 1, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 460, 220 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 500, 300 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 500, 300 ) );
	steps.push( record( controls, c ) );

	controls.enableRotate = false;
	controls._onPointerDown( touch( 1, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 450, 210 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 450, 210 ) );
	steps.push( record( controls, c ) );

	scenarios.touch_one_finger_rotate = steps;

}

// 15. One-finger touch pan: screen-space, world-space, and disabled.
{

	const c = camera();
	const controls = controlsOn( c );
	controls.touches.ONE = THREE.TOUCH.PAN;
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( touch( 1, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 480, 190 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 420, 300 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 420, 300 ) );
	steps.push( record( controls, c ) );

	controls.screenSpacePanning = false;
	controls._onPointerDown( touch( 1, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 470, 200 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 470, 200 ) );
	steps.push( record( controls, c ) );

	controls.enablePan = false;
	controls._onPointerDown( touch( 1, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 450, 220 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 450, 220 ) );
	steps.push( record( controls, c ) );

	scenarios.touch_one_finger_pan = steps;

}

// 16. Two-finger touch dolly-pan, finger lift back to one-finger rotate, and
// zoomToCursor midpoint zoom.
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 450, 250 ) );
	steps.push( record( controls, c ) );

	controls._onPointerMove( touch( 1, 310, 230 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 510, 230 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	controls._onPointerMove( touch( 1, 360, 270 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 440, 270 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	// Lifting finger 2 re-enters one-finger touch start for finger 1.
	controls._onPointerUp( touch( 2, 440, 270 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 420, 240 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 420, 240 ) );
	steps.push( record( controls, c ) );

	// Zoom to cursor tracks the midpoint of the two fingers.
	controls.zoomToCursor = true;
	controls._onPointerDown( touch( 1, 200, 140 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 320, 220 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 380, 260 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 200, 140 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 380, 260 ) );
	steps.push( record( controls, c ) );

	scenarios.touch_two_finger_dolly_pan = steps;

}

// 17. Two-finger touch dolly-rotate, first-finger lift, and per-flag disables.
{

	const c = camera();
	const controls = controlsOn( c );
	controls.touches.TWO = THREE.TOUCH.DOLLY_ROTATE;
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 450, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 330, 210 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 510, 230 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	// Lift the first finger; finger 2 remains and becomes the single finger.
	controls._onPointerUp( touch( 1, 330, 210 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 560, 280 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 560, 280 ) );
	steps.push( record( controls, c ) );

	// enableZoom = false: two-finger DOLLY_ROTATE still rotates.
	controls.enableZoom = false;
	controls._onPointerDown( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 450, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 520, 200 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 520, 200 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );

	// enableRotate = false: two-finger DOLLY_ROTATE dollies only, and lifting
	// finger 2 re-enters disabled one-finger rotate (state -> NONE, no start).
	controls.enableZoom = true;
	controls.enableRotate = false;
	controls._onPointerDown( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 450, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 530, 250 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 530, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 410, 200 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 410, 200 ) );
	steps.push( record( controls, c ) );

	scenarios.touch_two_finger_dolly_rotate = steps;

}

// 18. Touch edge cases: null mappings, disabled two-finger early return,
// three-finger transitions, and damped two-finger coasting.
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	// Null mappings emit no start and do not move, while last up still emits end.
	controls.touches.ONE = null;
	controls.touches.TWO = null;
	controls._onPointerDown( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 450, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 500, 200 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 500, 200 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );

	// Disabled DOLLY_PAN returns early, preserving TOUCH_ROTATE across two fingers.
	controls.touches.ONE = THREE.TOUCH.ROTATE;
	controls.touches.TWO = THREE.TOUCH.DOLLY_PAN;
	controls.enableZoom = false;
	controls.enablePan = false;
	controls._onPointerDown( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 450, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 510, 210 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 510, 210 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls.enableZoom = true;
	controls.enablePan = true;

	// Three fingers drop state to NONE until only one finger remains.
	controls._onPointerDown( touch( 1, 300, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 3, 500, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 3, 540, 220 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 3, 540, 220 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 440, 220 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 440, 220 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 340, 220 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 340, 220 ) );
	steps.push( record( controls, c ) );

	// Damped two-finger dolly-pan coasts on update() after release.
	controls.enableDamping = true;
	controls.dampingFactor = 0.2;
	controls._onPointerDown( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 450, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 520, 210 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 520, 210 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	for ( let i = 0; i < 3; i ++ ) {

		const changed = controls.update();
		c.updateMatrixWorld();
		steps.push( record( controls, c, changed ) );

	}

	scenarios.touch_edge_cases = steps;

}

// 19. Orthographic rotate: plain left drag, polar and azimuth clamps.
{

	const c = orthoCamera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 0, 400, 250 ) );
	controls._onPointerMove( pointer( 0, 460, 220 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	controls._onPointerMove( pointer( 0, 500, 300 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	controls._onPointerUp( pointer( 0, 500, 300 ) );
	steps.push( record( controls, c, controls.update() ) );

	controls.minPolarAngle = Math.PI / 4;
	controls.maxPolarAngle = Math.PI / 1.5;
	controls.minAzimuthAngle = - 0.3;
	controls.maxAzimuthAngle = 0.9;
	controls._onPointerDown( pointer( 0, 400, 250 ) );
	controls._onPointerMove( pointer( 0, 750, 20 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( pointer( 0, 50, 490 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 0, 50, 490 ) );
	steps.push( record( controls, c ) );

	scenarios.ortho_rotate = steps;

}

// 20. Orthographic damping and auto-rotate: damped rotate, damped pan, and coasting.
{

	const c = orthoCamera();
	const controls = controlsOn( c );
	controls.enableDamping = true;
	controls.dampingFactor = 0.1;
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 0, 400, 250 ) );
	controls._onPointerMove( pointer( 0, 470, 210 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 0, 470, 210 ) );
	steps.push( record( controls, c ) );

	for ( let i = 0; i < 4; i ++ ) {

		const changed = controls.update();
		c.updateMatrixWorld();
		steps.push( record( controls, c, changed ) );

	}

	controls._onPointerDown( pointer( 2, 400, 250 ) );
	controls._onPointerMove( pointer( 2, 480, 190 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 2, 480, 190 ) );
	steps.push( record( controls, c ) );

	for ( let i = 0; i < 4; i ++ ) {

		const changed = controls.update();
		c.updateMatrixWorld();
		steps.push( record( controls, c, changed ) );

	}

	controls.autoRotate = true;
	controls.autoRotateSpeed = 1.5;
	for ( let i = 0; i < 3; i ++ ) {

		const changed = controls.update( 1 / 60 );
		c.updateMatrixWorld();
		steps.push( record( controls, c, changed ) );

	}

	scenarios.ortho_damped = steps;

}

// 21. Orthographic pan (screen-space, world-space, zoomed) and arrow keys.
{

	const c = orthoCamera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	// Screen-space right drag.
	controls._onPointerDown( pointer( 2, 400, 250 ) );
	controls._onPointerMove( pointer( 2, 480, 190 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( pointer( 2, 420, 300 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 2, 420, 300 ) );
	steps.push( record( controls, c ) );

	// World-space right drag.
	controls.screenSpacePanning = false;
	controls._onPointerDown( pointer( 2, 400, 250 ) );
	controls._onPointerMove( pointer( 2, 470, 200 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 2, 470, 200 ) );
	steps.push( record( controls, c ) );
	controls.screenSpacePanning = true;

	// Pan at zoom != 1 scales inversely with camera.zoom.
	c.zoom = 2.5;
	c.updateProjectionMatrix();
	controls._onPointerDown( pointer( 0, 400, 250, { shiftKey: true } ) );
	controls._onPointerMove( pointer( 0, 500, 180, { shiftKey: true } ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 0, 500, 180, { shiftKey: true } ) );
	steps.push( record( controls, c ) );

	// Arrow keys: pan and shifted rotate.
	for ( const shiftKey of [ false, true ] ) {

		for ( const code of [ 'ArrowLeft', 'ArrowUp', 'ArrowRight', 'ArrowDown' ] ) {

			controls._onKeyDown( { code, ctrlKey: false, metaKey: false, shiftKey, preventDefault: () => {} } );
			c.updateMatrixWorld();
			steps.push( record( controls, c ) );

		}

	}

	scenarios.ortho_pan_and_keys = steps;

}

// 22. Orthographic wheel zoom, middle-drag dolly, zoom limits and distance clamp.
{

	const c = orthoCamera();
	const controls = controlsOn( c );
	controls.minZoom = 0.5;
	controls.maxZoom = 2.0;
	const steps = [ record( controls, c ) ];

	// Zoom in past maxZoom.
	for ( let i = 0; i < 16; i ++ ) {

		controls._onMouseWheel( wheel( 400, 250, - 120 ) );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	// Zoom out past minZoom.
	for ( let i = 0; i < 30; i ++ ) {

		controls._onMouseWheel( wheel( 400, 250, 120 ) );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	// Line, Page deltaModes and ctrlKey pinch.
	controls._onMouseWheel( wheel( 400, 250, - 3, 1 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onMouseWheel( wheel( 400, 250, - 1, 2 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onMouseWheel( wheel( 400, 250, - 10, 0, true ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	// Middle-button drag dolly (down zooms out, up zooms in).
	controls._onPointerDown( pointer( 1, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( pointer( 1, 400, 340 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( pointer( 1, 400, 180 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( pointer( 1, 400, 180 ) );
	steps.push( record( controls, c ) );

	// Distance limits still clamp spherical.radius on orthographic update().
	controls.minDistance = 8;
	controls.maxDistance = 12;
	steps.push( record( controls, c, controls.update() ) );
	controls.minDistance = 1;
	controls.maxDistance = 4;
	steps.push( record( controls, c, controls.update() ) );

	scenarios.ortho_zoom_and_limits = steps;

}

// 23. Orthographic zoomToCursor: asymmetric frustum, screen-space, world-space
// (above and below tilt limit), and clamped at maxZoom.
{

	const c = orthoCamera( - 6, 10, 6, - 4 );
	const controls = controlsOn( c );
	controls.zoomToCursor = true;
	controls.maxZoom = 2.0;
	const steps = [ record( controls, c ) ];

	// Immediately after construction (no intervening updateMatrixWorld).
	for ( const [ x, y, dy ] of [
		[ 200, 120, - 120 ],
		[ 650, 400, - 120 ],
		[ 150, 350, 120 ],
		[ 600, 100, - 600 ],
		[ 600, 100, - 600 ]
	] ) {

		controls._onMouseWheel( wheel( x, y, dy ) );
		c.updateMatrixWorld();
		steps.push( record( controls, c ) );

	}

	// World-space panning above tilt limit (ray intersects ground plane).
	controls.screenSpacePanning = false;
	controls.maxZoom = Infinity;
	controls._onMouseWheel( wheel( 240, 160, - 120 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onMouseWheel( wheel( 560, 320, 120 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	// Below tilt limit (near horizon): target is left in place and camera looks at it.
	c.position.set( 3, 0.2, 5 );
	controls.target.set( 0, 0, 0 );
	controls.update();
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onMouseWheel( wheel( 240, 160, - 120 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	scenarios.ortho_zoom_to_cursor = steps;

}

// 24. Orthographic touch: one-finger rotate/pan, two-finger dolly-pan/dolly-rotate,
// finger lift, zoomToCursor midpoint, and damped coasting.
{

	const c = orthoCamera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	// One-finger rotate.
	controls._onPointerDown( touch( 1, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 460, 220 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 460, 220 ) );
	steps.push( record( controls, c ) );

	// One-finger pan (screen-space then world-space).
	controls.touches.ONE = THREE.TOUCH.PAN;
	controls._onPointerDown( touch( 1, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 480, 190 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 480, 190 ) );
	steps.push( record( controls, c ) );
	controls.screenSpacePanning = false;
	controls._onPointerDown( touch( 1, 400, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 450, 210 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 450, 210 ) );
	steps.push( record( controls, c ) );
	controls.screenSpacePanning = true;
	controls.touches.ONE = THREE.TOUCH.ROTATE;

	// Two-finger dolly-pan, finger lift back to one-finger rotate.
	controls._onPointerDown( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 450, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 310, 230 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 510, 230 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 510, 230 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 360, 200 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 360, 200 ) );
	steps.push( record( controls, c ) );

	// Two-finger dolly-rotate.
	controls.touches.TWO = THREE.TOUCH.DOLLY_ROTATE;
	controls._onPointerDown( touch( 1, 350, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 450, 250 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 1, 330, 210 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 510, 240 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 330, 210 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 510, 240 ) );
	steps.push( record( controls, c ) );

	// Two-finger dolly-pan with zoomToCursor and damping.
	controls.touches.TWO = THREE.TOUCH.DOLLY_PAN;
	controls.zoomToCursor = true;
	controls.enableDamping = true;
	controls.dampingFactor = 0.2;
	controls._onPointerDown( touch( 1, 200, 140 ) );
	steps.push( record( controls, c ) );
	controls._onPointerDown( touch( 2, 320, 220 ) );
	steps.push( record( controls, c ) );
	controls._onPointerMove( touch( 2, 380, 260 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 1, 200, 140 ) );
	steps.push( record( controls, c ) );
	controls._onPointerUp( touch( 2, 380, 260 ) );
	steps.push( record( controls, c ) );
	for ( let i = 0; i < 3; i ++ ) {

		const changed = controls.update();
		c.updateMatrixWorld();
		steps.push( record( controls, c, changed ) );

	}

	scenarios.ortho_touch = steps;

}

// 25. Orthographic saveState / reset with zoom, and event order.
{

	const c = orthoCamera();
	c.zoom = 1.5;
	c.updateProjectionMatrix();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	// Zoom-only wheel change, then reset (single change event).
	controls._onMouseWheel( wheel( 400, 250, - 120 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls.reset();
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	// Move + zoom, saveState, move + zoom again, then reset to saved state.
	controls._onPointerDown( pointer( 0, 400, 250 ) );
	controls._onPointerMove( pointer( 0, 480, 210 ) );
	controls._onPointerUp( pointer( 0, 480, 210 ) );
	controls._onMouseWheel( wheel( 400, 250, - 120 ) );
	c.updateMatrixWorld();
	controls.saveState();
	steps.push( record( controls, c ) );

	controls._onPointerDown( pointer( 2, 400, 250 ) );
	controls._onPointerMove( pointer( 2, 470, 300 ) );
	controls._onPointerUp( pointer( 2, 470, 300 ) );
	controls._onMouseWheel( wheel( 400, 250, 240 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	// Reset after movement + zoom dispatches two change events; second reset dispatches one.
	controls.reset();
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );
	controls.reset();
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	// Clamped zoom wheel emits start and end without change.
	controls.maxZoom = c.zoom;
	controls._onMouseWheel( wheel( 400, 250, - 120 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	// Clamping zoom via minZoom on plain update() returns true and emits change.
	controls.minZoom = c.zoom + 0.5;
	controls.maxZoom = Infinity;
	steps.push( record( controls, c, controls.update() ) );

	scenarios.ortho_save_reset_and_events = steps;

}

// 26. Perspective rotate followed by pan with no updateMatrixWorld() in between:
// verifies update() refreshes matrixWorld before lookAt() as three.js does.
{

	const c = camera();
	const controls = controlsOn( c );
	const steps = [ record( controls, c ) ];

	controls._onPointerDown( pointer( 0, 400, 250 ) );
	controls._onPointerMove( pointer( 0, 520, 190 ) );
	controls._onPointerMove( pointer( 0, 600, 260 ) );
	controls._onPointerUp( pointer( 0, 600, 260 ) );
	// Intentionally skip c.updateMatrixWorld() before panning.
	steps.push( record( controls, c ) );

	controls._onPointerDown( pointer( 2, 400, 250 ) );
	controls._onPointerMove( pointer( 2, 490, 180 ) );
	controls._onPointerMove( pointer( 2, 430, 290 ) );
	controls._onPointerUp( pointer( 2, 430, 290 ) );
	c.updateMatrixWorld();
	steps.push( record( controls, c ) );

	scenarios.rotate_then_pan_without_matrix_update = steps;

}

process.stdout.write( JSON.stringify( scenarios ) );
