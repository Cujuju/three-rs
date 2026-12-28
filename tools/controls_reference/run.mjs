// Runs one scenario: builds the camera and the controls, makes each scripted
// call, and records the state after it.

import { createDom, LEFT, TOP } from './dom.mjs';

const WIDTH = 800;
const HEIGHT = 500;

const BUTTONS = { left: 0, middle: 1, right: 2, other: 3 };
const DELTA_MODES = { pixel: 0, line: 1, page: 2 };

const EVENTS = [ 'start', 'change', 'end', 'lock', 'unlock', 'dragstart', 'drag', 'dragend', 'hoveron', 'hoveroff' ];

function createCamera( THREE, { type = 'perspective', position = [ 3, 4, 5 ], up = [ 0, 1, 0 ], zoom = 1, lookAt, parent } ) {

	const camera = type === 'perspective'
		? new THREE.PerspectiveCamera( 45, WIDTH / HEIGHT, 0.25, 200 )
		: new THREE.OrthographicCamera( - 8, 8, 5, - 5, 0.1, 200 );
	camera.position.set( ...position );
	camera.up.set( ...up );
	camera.zoom = zoom;
	camera.updateProjectionMatrix();
	if ( parent ) {

		const node = new THREE.Object3D();
		node.position.set( ...parent.position );
		node.quaternion.set( ...parent.quaternion ).normalize();
		node.add( camera );
		node.updateMatrixWorld();

	}

	if ( lookAt ) camera.lookAt( ...lookAt );
	camera.updateMatrixWorld();
	return camera;

}

// What `DragControls` drags: a lone box, two boxes in nested, transformed
// groups, and one in none.
function createObjects( THREE ) {

	const box = ( name, x, y, z ) => {

		const mesh = new THREE.Mesh( new THREE.BoxGeometry( 1, 1, 1 ), new THREE.MeshBasicMaterial() );
		mesh.name = name;
		mesh.position.set( x, y, z );
		return mesh;

	};

	const scene = new THREE.Scene();
	const outer = new THREE.Group();
	outer.name = 'outer';
	outer.position.set( 1.5, 0.5, - 0.5 );
	outer.rotation.set( 0.3, 0.4, - 0.2 );
	outer.scale.set( 1.5, 1.2, 0.8 );
	const inner = new THREE.Group();
	inner.name = 'inner';
	inner.position.set( 0.2, 0.3, 0.1 );
	const a = box( 'a', - 1.5, 0, 0 );
	const b = box( 'b', 0, 0, 0 );
	const c = box( 'c', 0, 1.4, 0 );
	scene.add( a, outer );
	outer.add( inner );
	inner.add( b );
	b.add( c );
	scene.updateMatrixWorld();
	return { scene, all: { a, b, c, inner, outer } };

}

function constant( THREE, field, value ) {

	if ( field.startsWith( 'mouseButtons.' ) ) return THREE.MOUSE[ value ] ?? null;
	if ( field.startsWith( 'touches.' ) ) return THREE.TOUCH[ value ] ?? null;
	return value;

}

function assign( THREE, root, field, value ) {

	const keys = field.split( '.' );
	const last = keys.pop();
	const owner = keys.reduce( ( o, k ) => o[ k ], root );
	if ( ! ( last in owner ) ) throw new Error( `no field ${ field }` );
	if ( owner[ last ]?.isVector3 ) owner[ last ].set( ...value );
	else owner[ last ] = constant( THREE, field, value );

}

export function runScenario( THREE, Class, control, setup, script ) {

	const dom = createDom( WIDTH, HEIGHT );
	const camera = createCamera( THREE, setup.camera ?? {} );
	const objects = control === 'drag' ? createObjects( THREE ) : null;
	const scene = control === 'arcball' && setup.scene !== false ? createObjects( THREE ).scene : null;
	const element = setup.wholeWindow ? dom.document : dom.element;

	const controls = objects
		? new Class( ( setup.objects ?? [ 'a', 'outer' ] ).map( ( n ) => objects.all[ n ] ), camera, element )
		: control === 'arcball' ? new Class( camera, element, scene ) : new Class( camera, element );
	if ( control === 'orbit' || control === 'map' ) controls.listenToKeyEvents( dom.window );

	const events = [];
	for ( const type of EVENTS ) {

		controls.addEventListener( type, ( e ) => events.push( e.object ? `${ type }:${ e.object.name }` : type ) );

	}

	const [ left, top ] = setup.wholeWindow ? [ 0, 0 ] : [ LEFT, TOP ];
	// The fingers that are down; the first of them is the primary pointer.
	const fingers = new Set();
	let primary = null;
	const isPrimary = ( op, { id = 1, type = 'mouse' } ) => {

		if ( type !== 'touch' ) return true;
		if ( op === 'down' && fingers.size === 0 ) primary = id;
		if ( op === 'down' ) fingers.add( id );
		if ( op === 'up' || op === 'cancel' ) fingers.delete( id );
		return id === primary;

	};

	const pointerEvent = ( { id = 1, type = 'mouse', button = 'left', x, y, ctrl = false, meta = false, shift = false } ) => ( {
		pointerId: id, pointerType: type, button: BUTTONS[ button ],
		clientX: x + left, clientY: y + top, pageX: x + left, pageY: y + top,
		ctrlKey: ctrl, metaKey: meta, shiftKey: shift, timeStamp: dom.now
	} );
	const pointer = ( op, a ) => dom.dispatch( `pointer${ op }`, { ...pointerEvent( a ), isPrimary: isPrimary( op, a ) } );

	const ops = {
		down: ( a ) => pointer( 'down', a ),
		move: ( a ) => pointer( 'move', a ),
		up: ( a ) => pointer( 'up', a ),
		cancel: ( a ) => pointer( 'cancel', a ),
		wheel: ( { x = 0, y = 0, dx = 0, dy, mode = 'pixel', ctrl = false, meta = false, shift = false } ) => dom.dispatch( 'wheel', {
			clientX: x + left, clientY: y + top, deltaX: dx, deltaY: dy, deltaMode: DELTA_MODES[ mode ],
			ctrlKey: ctrl, metaKey: meta, shiftKey: shift, preventDefault: () => {}
		} ),
		// Lets `ms` pass, and with `frame` runs the animation frames after it.
		wait: ( { ms, frame = false } ) => {

			dom.now += ms;
			if ( frame ) dom.runFrames();

		},
		mouseaction: ( { operation, mouse, key = null } ) => {

			const input = BUTTONS[ mouse ] ?? mouse;
			return operation === null ? controls.unsetMouseAction( input, key ) : controls.setMouseAction( operation, input, key );

		},
		restore: ( { state } ) => controls.setStateFromJSON( JSON.stringify( state ) ),
		setcamera: () => controls.setCamera( camera ),
		resize: ( { width, height } ) => {

			dom.resize( width, height );
			camera.aspect = width / height;
			camera.updateProjectionMatrix();
			dom.dispatch( 'resize', {} );

		},
		keydown: ( { code, shift = false } ) => dom.dispatch( 'keydown', { code, ctrlKey: false, metaKey: false, shiftKey: shift, altKey: false, preventDefault: () => {} } ),
		keyup: ( { code } ) => dom.dispatch( 'keyup', { code } ),
		mousemove: ( { dx, dy } ) => dom.dispatch( 'mousemove', { movementX: dx, movementY: dy } ),
		lockchange: ( { locked } ) => {

			dom.document.pointerLockElement = locked ? dom.element : null;
			dom.dispatch( 'pointerlockchange', {} );

		},

		// `controls.<field> = value`
		set: ( { field, value } ) => assign( THREE, controls, field, value ),
		// `controls.<method>( …args )`
		call: ( { method, args = [] } ) => void controls[ method ]( ...args ),
		update: ( { delta = null } = {} ) => controls.update( ...( delta === null ? [] : [ delta ] ) ),
		connect: ( { width, height } ) => {

			dom.resize( width, height );
			controls.connect( element );
			if ( controls.handleResize ) controls.handleResize();

		},
		disconnect: () => controls.disconnect(),
		camera: ( { field, value } ) => assign( THREE, camera, field, value ),
		// What a renderer does to the matrices.
		render: () => {

			( objects?.scene ?? scene )?.updateMatrixWorld();
			( camera.parent ?? camera ).updateMatrixWorld();

		}
	};

	const state = ( returned ) => {

		const s = {
			position: camera.position.toArray(),
			quaternion: camera.quaternion.toArray(),
			rotation: camera.rotation.toArray().slice( 0, 3 ),
			up: camera.up.toArray(),
			zoom: camera.zoom,
			projection: camera.projectionMatrix.elements[ 0 ],
			returned: typeof returned === 'boolean' ? returned : null,
			cursor: dom.element.style.cursor,
			events: events.splice( 0 ),
			requests: dom.requests.splice( 0 )
		};
		if ( controls.target ) s.target = controls.target.toArray();
		if ( controls.getDistance ) {

			s.distance = controls.getDistance();
			s.polar = controls.getPolarAngle();
			s.azimuth = controls.getAzimuthalAngle();

		}

		if ( controls.getDirection ) {

			s.direction = controls.getDirection( new THREE.Vector3() ).toArray();
			s.locked = controls.isLocked;

		}

		if ( control === 'arcball' ) {

			const gizmos = controls._gizmos;
			const grid = controls._grid;
			Object.assign( s, {
				near: camera.near,
				far: camera.far,
				gizmos: [ ...gizmos.position.toArray(), ...gizmos.quaternion.toArray(), ...gizmos.scale.toArray() ],
				radius: gizmos.children[ 0 ].geometry.attributes.position.getX( 0 ),
				opacity: gizmos.children[ 0 ].material.opacity,
				visible: gizmos.visible,
				grid: grid && [ ...grid.position.toArray(), ...grid.quaternion.toArray(), grid.geometry.attributes.position.getX( 0 ) ],
				sceneChildren: scene ? scene.children.length : 0,
				animating: dom.frames.size > 0,
				copied: dom.clipboard
			} );

		}

		if ( objects ) {

			for ( const [ name, o ] of Object.entries( objects.all ) ) s[ name ] = [ ...o.position.toArray(), ...o.quaternion.toArray() ];

		}

		return s;

	};

	const recorded = [];
	let previous = {};
	const record = ( op, args, returned ) => {

		const now = state( returned );
		const changed = Object.fromEntries( Object.entries( now ).filter( ( [ k, v ] ) => JSON.stringify( v ) !== JSON.stringify( previous[ k ] ) ) );
		if ( args.leavePole ) {

			// YXZ recovers pitch from asin(-m23). Roll is zero, so the two adjacent
			// inputs differ only by a local X rotation on this unclamped move.
			const sine = Math.min( previous.direction[ 1 ], 1 );
			const below = 1 - Number.EPSILON / 2;
			if ( sine !== below && sine !== 1 ) throw new Error( 'Unexpected pole pitch' );
			const offset = Math.PI / 2 - Math.asin( below );
			const other = camera.clone().rotateX( sine === below ? offset : - offset );
			const pose = camera => ( {
				quaternion: camera.quaternion.toArray(),
				rotation: camera.rotation.toArray().slice( 0, 3 ),
				direction: camera.getWorldDirection( new THREE.Vector3() ).toArray()
			} );
			// Keep the fixture order stable across JS math libraries.
			args = { ...args, exactPolePose: pose( sine === below ? other : camera ) };
			if ( sine === 1 ) Object.assign( changed, pose( other ) );

		}
		if ( JSON.stringify( now ).includes( 'null,' ) && /\[null|null\]/.test( JSON.stringify( now ) ) ) throw new Error( `NaN after ${ op } ${ JSON.stringify( args ) }` );
		previous = now;
		recorded.push( [ op, args, changed ] );

	};

	record( 'start', {} );
	for ( const [ op, args = {} ] of script ) record( op, args, ops[ op ]( args ) );
	return recorded;

}
