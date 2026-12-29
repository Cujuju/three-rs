// Runs three.js' own `CSS2DRenderer` and `CSS2DObject` under node with a
// stubbed `document` and writes each scenario's projected positions,
// visibility, center/rotation transforms and `zIndex` values into
// `tests/fixtures/css2d_renderer.json`, which `tests/addons_css2d_renderer.rs`
// replays the Rust port against.
//
//   node tools/css2d_renderer_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to verify
// the fixture has not drifted against the pinned three.js.
//
// # Stubbed DOM
//
// `CSS2DObject` and `CSS2DRenderer` touch `document.createElement( 'div' )`,
// `element.style.*`, `setAttribute`, `appendChild`, `remove`, `parentNode`,
// `cloneNode` and `ownerDocument.defaultView.Element`. The stub below records
// the exact strings three.js writes into `element.style` (`display`,
// `transformOrigin`, `transform`, `zIndex`), and this script parses those
// strings back out so the comparison is against the unmodified renderer.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/css2d_renderer.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

if ( THREE.REVISION !== '187dev' ) {

	throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

}

const source = fs
	.readFileSync( path.join( threeDir, 'examples/jsm/renderers/CSS2DRenderer.js' ), 'utf8' )
	.replace( /from 'three'/g, `from '${ buildUrl }'` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-css2d-' ) );
fs.writeFileSync( path.join( temporary, 'CSS2DRenderer.js' ), source );

const { CSS2DObject, CSS2DRenderer } = await import(
	pathToFileURL( path.join( temporary, 'CSS2DRenderer.js' ) ).href
);
fs.rmSync( temporary, { recursive: true, force: true } );

class StubElement {

	constructor( tagName = 'div' ) {

		this.tagName = tagName.toUpperCase();
		this.style = {};
		this.attributes = {};
		this.children = [];
		this.parentNode = null;
		this.ownerDocument = stubDocument;

	}

	setAttribute( name, value ) {

		this.attributes[ name ] = String( value );

	}

	appendChild( child ) {

		if ( child.parentNode ) child.remove();
		child.parentNode = this;
		this.children.push( child );
		return child;

	}

	remove() {

		if ( ! this.parentNode ) return;
		const idx = this.parentNode.children.indexOf( this );
		if ( idx !== - 1 ) this.parentNode.children.splice( idx, 1 );
		this.parentNode = null;

	}

	cloneNode() {

		return new StubElement( this.tagName );

	}

}

const stubDocument = {
	defaultView: { Element: StubElement },
	createElement( tag ) {

		return new StubElement( tag );

	},
};

globalThis.document = stubDocument;

const WIDTH = 800;
const HEIGHT = 600;

function makeLabel( name, x = 0, y = 0, z = 0 ) {

	const obj = new CSS2DObject();
	obj.name = name;
	obj.position.set( x, y, z );
	return obj;

}

const TRANSFORM_RE = /^translate\(([-\deE.+]+)%, ([-\deE.+]+)%\) translate\(([-\deE.+]+)px, ([-\deE.+]+)px\) rotate\(([-\deE.+]+)rad\)$/;
const ORIGIN_RE = /^([-\deE.+]+)% ([-\deE.+]+)%$/;

function parseElement( label ) {

	const style = label.element.style;
	const visible = style.display === '';
	const zIndex = style.zIndex !== undefined ? Number( style.zIndex ) : null;

	if ( ! visible ) {

		return {
			name: label.name,
			visible: false,
			position: null,
			center: [ label.center.x, label.center.y ],
			rotation_2d: label.rotation2D,
			z_index: zIndex,
		};

	}

	const m = TRANSFORM_RE.exec( style.transform );
	if ( ! m ) throw new Error( `unexpected transform on ${ label.name }: ${ style.transform }` );
	const o = ORIGIN_RE.exec( style.transformOrigin );
	if ( ! o ) throw new Error( `unexpected transformOrigin on ${ label.name }: ${ style.transformOrigin }` );

	const negCx = Number( m[ 1 ] );
	const negCy = Number( m[ 2 ] );
	const tx = Number( m[ 3 ] );
	const ty = Number( m[ 4 ] );
	const cssAngle = Number( m[ 5 ] );
	const originCx = Number( o[ 1 ] );
	const originCy = Number( o[ 2 ] );

	if ( Math.abs( negCx + originCx ) > 1e-12 || Math.abs( negCy + originCy ) > 1e-12 ) {

		throw new Error( `center mismatch on ${ label.name }` );

	}

	return {
		name: label.name,
		visible: true,
		position: [ tx, ty ],
		center: [ originCx / 100, originCy / 100 ],
		// CSS rotate angle is `-rotation2D`.
		rotation_2d: - cssAngle,
		z_index: zIndex,
	};

}

function collectLabels( root ) {

	const labels = [];
	root.traverse( ( obj ) => {

		if ( obj.isCSS2DObject ) labels.push( obj );

	} );
	return labels;

}

function renderSnapshot( renderer, scene, camera ) {

	renderer.render( scene, camera );
	return collectLabels( scene ).map( parseElement );

}

function makeRenderer( width = WIDTH, height = HEIGHT ) {

	const renderer = new CSS2DRenderer();
	renderer.setSize( width, height );
	return renderer;

}

function perspectiveHierarchy() {

	const scene = new THREE.Scene();

	const rootLabel = makeLabel( 'root', 0, 0, 0 );
	scene.add( rootLabel );

	const parent = new THREE.Group();
	parent.position.set( 1.5, - 0.5, - 2.0 );
	parent.rotation.set( 0.3, 0.8, - 0.25 );
	parent.scale.set( 1.5, 0.75, 2.0 );
	scene.add( parent );

	const child = new THREE.Group();
	child.position.set( - 1.0, 2.0, 0.5 );
	child.rotation.set( - 0.5, 0.4, 1.1 );
	parent.add( child );

	const nested = makeLabel( 'nested', 0.4, - 0.6, 0.8 );
	nested.center.set( 0.0, 1.0 );
	nested.rotation2D = 0.45;
	child.add( nested );

	const grandChild = makeLabel( 'grandchild_of_label', 0.5, 0.25, - 0.3 );
	grandChild.center.set( 1.0, 0.25 );
	grandChild.rotation2D = - 1.2;
	nested.add( grandChild );

	// Inside z frustum, outside x viewport: still visible in CSS2DRenderer.
	const offscreenLateral = makeLabel( 'offscreen_lateral', 25.0, 0.0, 0.0 );
	offscreenLateral.center.set( 0.0, 0.0 );
	scene.add( offscreenLateral );

	const camera = new THREE.PerspectiveCamera( 50, WIDTH / HEIGHT, 0.5, 100 );
	camera.position.set( 2.0, 3.0, 8.0 );
	camera.lookAt( 0.5, 0.0, - 1.0 );

	const renderer = makeRenderer();
	return { frames: [ renderSnapshot( renderer, scene, camera ) ] };

}

function hiddenAncestors() {

	const scene = new THREE.Scene();

	const visibleLabel = makeLabel( 'visible', 0, 0, 0 );
	scene.add( visibleLabel );

	const selfHidden = makeLabel( 'self_hidden', 1, 0, 0 );
	selfHidden.visible = false;
	scene.add( selfHidden );

	const hiddenGroup = new THREE.Group();
	hiddenGroup.position.set( - 1, 0, 0 );
	hiddenGroup.visible = false;
	scene.add( hiddenGroup );

	const childOfHidden = makeLabel( 'child_of_hidden', 0, 1, 0 );
	hiddenGroup.add( childOfHidden );

	const deepGroup = new THREE.Group();
	hiddenGroup.add( deepGroup );
	const deepChild = makeLabel( 'deep_child_of_hidden', 0, - 1, 0 );
	deepGroup.add( deepChild );

	const toggleGroup = new THREE.Group();
	toggleGroup.position.set( 0, 1.5, - 1 );
	scene.add( toggleGroup );
	const toggleLabel = makeLabel( 'toggled', 0.2, 0.3, 0 );
	toggleGroup.add( toggleLabel );

	const camera = new THREE.PerspectiveCamera( 50, WIDTH / HEIGHT, 0.1, 100 );
	camera.position.set( 0, 0, 6 );

	const renderer = makeRenderer();
	const frame1 = renderSnapshot( renderer, scene, camera );

	// Hide toggleGroup on frame 2: toggleLabel must become hidden, and a fresh
	// renderer's zIndex reflects only the remaining visible-tree labels.
	toggleGroup.visible = false;
	const frame2 = renderSnapshot( makeRenderer(), scene, camera );

	return { frames: [ frame1, frame2 ] };

}

function layers() {

	const scene = new THREE.Scene();

	const layer0 = makeLabel( 'layer0', - 1, 0, 0 );
	scene.add( layer0 );

	const layer1 = makeLabel( 'layer1', 0, 0, 0 );
	layer1.layers.set( 1 );
	scene.add( layer1 );

	// Child of a layer-1 label on layer 0: still visible because layers do not
	// hide descendants.
	const layer0UnderLayer1 = makeLabel( 'layer0_under_layer1', 0.5, 0.5, 0 );
	layer1.add( layer0UnderLayer1 );

	const layer2 = makeLabel( 'layer2', 1, 0, 0 );
	layer2.layers.set( 2 );
	scene.add( layer2 );

	const camera = new THREE.PerspectiveCamera( 50, WIDTH / HEIGHT, 0.1, 100 );
	camera.position.set( 0, 0, 6 );
	camera.layers.enable( 2 );

	const renderer = makeRenderer();
	return { frames: [ renderSnapshot( renderer, scene, camera ) ] };

}

function frustumBounds() {

	const scene = new THREE.Scene();

	// Camera at z = 10 looking down -Z, near = 2, far = 20 -> visible z in [-10, 8].
	const inNear = makeLabel( 'in_near', - 1, 0, 7.5 );
	const inMid = makeLabel( 'in_mid', 0, 0, 0.0 );
	const inFar = makeLabel( 'in_far', 1, 0, - 9.5 );
	const closerThanNear = makeLabel( 'closer_than_near', 0, 0.5, 8.8 );
	const atCamera = makeLabel( 'at_camera', 0, 0, 10.0 );
	const behindCamera = makeLabel( 'behind_camera', 0, 0, 15.0 );
	const beyondFar = makeLabel( 'beyond_far', 0, 0, - 15.0 );

	// Child of a behind-camera label that is itself in front of the camera.
	const childOfBehind = makeLabel( 'child_of_behind', 0.5, - 0.5, - 15.0 );
	behindCamera.add( childOfBehind );

	for ( const l of [ inNear, inMid, inFar, closerThanNear, atCamera, behindCamera, beyondFar ] ) {

		scene.add( l );

	}

	const camera = new THREE.PerspectiveCamera( 60, WIDTH / HEIGHT, 2.0, 20.0 );
	camera.position.set( 0, 0, 10 );

	const renderer = makeRenderer();
	return { frames: [ renderSnapshot( renderer, scene, camera ) ] };

}

function ordering() {

	const scene = new THREE.Scene();

	// Camera at (0, 0, 10).
	// Two labels at identical distance (dist = 10) with default renderOrder = 0.
	const eqFirst = makeLabel( 'eq_first', 0, 0, 0 );
	const eqSecond = makeLabel( 'eq_second', 0, 0, 0 );
	// Different position, exact same squared distance (3^2 + 4^2 + 5^2 = 50) vs (0^2 + 5^2 + 5^2 = 50).
	const sphereA = makeLabel( 'sphere_a', 3, 4, 5 );
	const sphereB = makeLabel( 'sphere_b', 0, 5, 5 );

	const nearLabel = makeLabel( 'near', 0, 0, 6 );
	const farHighOrder = makeLabel( 'far_high_order', 0, 0, - 5 );
	farHighOrder.renderOrder = 2;

	const nearLowOrder = makeLabel( 'near_low_order', 0, 0, 7 );
	nearLowOrder.renderOrder = - 1;

	const tieHighOrderA = makeLabel( 'tie_order_a', 0, 0, 2 );
	tieHighOrderA.renderOrder = 2;
	const tieHighOrderB = makeLabel( 'tie_order_b', 0, 0, 2 );
	tieHighOrderB.renderOrder = 2;

	// Behind camera (visible-tree, still counted in zOrder) and hidden-subtree (not in zOrder).
	const behind = makeLabel( 'behind_for_z', 0, 0, 14 );
	const hidden = makeLabel( 'hidden_for_z', 0, 0, 4 );
	hidden.visible = false;

	for ( const l of [
		eqFirst,
		eqSecond,
		sphereA,
		sphereB,
		nearLabel,
		farHighOrder,
		nearLowOrder,
		tieHighOrderA,
		tieHighOrderB,
		behind,
		hidden,
	] ) {

		scene.add( l );

	}

	const camera = new THREE.PerspectiveCamera( 50, WIDTH / HEIGHT, 0.5, 50 );
	camera.position.set( 0, 0, 10 );

	const sortedRenderer = makeRenderer();
	const sorted = renderSnapshot( sortedRenderer, scene, camera );

	return { frames: [ sorted ] };

}

function sortObjectsFalse() {

	const scene = new THREE.Scene();

	const far = makeLabel( 'far', 0, 0, - 5 );
	const near = makeLabel( 'near', 0, 0, 5 );
	const highOrder = makeLabel( 'high_order', 0, 0, - 8 );
	highOrder.renderOrder = 10;

	scene.add( far );
	scene.add( near );
	scene.add( highOrder );

	const camera = new THREE.PerspectiveCamera( 50, WIDTH / HEIGHT, 0.5, 50 );
	camera.position.set( 0, 0, 10 );

	const renderer = makeRenderer();
	renderer.sortObjects = false;
	return { frames: [ renderSnapshot( renderer, scene, camera ) ] };

}

function orthographic() {

	const scene = new THREE.Scene();

	const parent = new THREE.Group();
	parent.position.set( 1, - 1, 0 );
	parent.rotation.set( 0.2, - 0.6, 0.35 );
	scene.add( parent );

	const nested = makeLabel( 'ortho_nested', 2, 1, - 1 );
	nested.center.set( 0.25, 0.75 );
	nested.rotation2D = - 0.6;
	parent.add( nested );

	// Camera at (0, 0, 10), near = 1, far = 30 -> visible z in [-20, 9].
	const mid = makeLabel( 'ortho_mid', - 3, 2, 0 );
	const closerThanNear = makeLabel( 'ortho_closer_than_near', 0, 0, 9.5 );
	const behindCamera = makeLabel( 'ortho_behind', 0, 0, 15 );
	const beyondFar = makeLabel( 'ortho_beyond_far', 0, 0, - 25 );

	const hiddenGroup = new THREE.Group();
	hiddenGroup.visible = false;
	scene.add( hiddenGroup );
	const hiddenChild = makeLabel( 'ortho_hidden', 0, 0, 0 );
	hiddenGroup.add( hiddenChild );

	const wrongLayer = makeLabel( 'ortho_wrong_layer', 2, 2, 2 );
	wrongLayer.layers.set( 3 );

	// Equal Euclidean distance from camera (0, 0, 10):
	// (3, 0, 6) -> 9 + 0 + 16 = 25; (0, 3, 6) -> 0 + 9 + 16 = 25.
	const eqA = makeLabel( 'ortho_eq_a', 3, 0, 6 );
	const eqB = makeLabel( 'ortho_eq_b', 0, 3, 6 );

	const highOrder = makeLabel( 'ortho_high_order', - 2, - 2, - 10 );
	highOrder.renderOrder = 3;

	for ( const l of [ mid, closerThanNear, behindCamera, beyondFar, wrongLayer, eqA, eqB, highOrder ] ) {

		scene.add( l );

	}

	const camera = new THREE.OrthographicCamera( - 10, 10, 8, - 8, 1, 30 );
	camera.position.set( 0, 0, 10 );
	camera.zoom = 1.25;
	camera.updateProjectionMatrix();

	const renderer = makeRenderer( 640, 480 );
	return { frames: [ renderSnapshot( renderer, scene, camera ) ] };

}

function autoUpdateAndParentedCamera() {

	const scene = new THREE.Scene();

	const target = makeLabel( 'target', 1, 0.5, - 2 );
	scene.add( target );

	const rig = new THREE.Group();
	rig.position.set( 0, 1, 6 );
	rig.rotation.set( 0, 0.25, 0 );
	scene.add( rig );

	const camera = new THREE.PerspectiveCamera( 50, WIDTH / HEIGHT, 0.1, 100 );
	camera.position.set( 0, 0, 2 );
	rig.add( camera );

	const renderer = makeRenderer();
	const frame1 = renderSnapshot( renderer, scene, camera );

	// Disable scene matrixWorldAutoUpdate and move the label: stays at frame 1.
	scene.matrixWorldAutoUpdate = false;
	target.position.set( - 4, 2, - 2 );
	const frame2 = renderSnapshot( renderer, scene, camera );

	// Re-enable scene updates, unparent camera, disable camera.matrixWorldAutoUpdate,
	// and move camera: camera keeps its previous matrixWorldInverse while target moves.
	scene.matrixWorldAutoUpdate = true;
	rig.remove( camera );
	camera.matrixWorldAutoUpdate = false;
	camera.position.set( 50, 50, 50 );
	const frame3 = renderSnapshot( renderer, scene, camera );

	return { frames: [ frame1, frame2, frame3 ] };

}

function scaledCamera() {

	const scene = new THREE.Scene();

	const a = makeLabel( 'scaled_a', 1.5, - 0.5, - 2.0 );
	const b = makeLabel( 'scaled_b', - 2.0, 1.0, 0.0 );
	scene.add( a, b );

	const camera = new THREE.PerspectiveCamera( 50, WIDTH / HEIGHT, 0.5, 100 );
	camera.position.set( 1.0, 2.0, 8.0 );
	camera.lookAt( 0.0, 0.0, 0.0 );
	camera.scale.set( 2.0, 0.5, 3.0 );

	const renderer = makeRenderer();
	return { frames: [ renderSnapshot( renderer, scene, camera ) ] };

}

// Trace the actual writes and hook boundaries, including a later hook
// changing an earlier label's renderOrder before the stacking pass.
function lifecycle() {

	const trace = [];
	const scene = new THREE.Scene();
	const camera = new THREE.PerspectiveCamera();
	camera.position.z = 5;
	const renderer = makeRenderer();

	function label( name ) {

		const object = makeLabel( name );
		const element = object.element;
		element.style = new Proxy( element.style, {
			set( style, key, value ) {

				if ( key === 'display' ) trace.push( [ name, 'visible', value === '' ] );
				if ( key === 'transform' ) trace.push( [ name, 'present', style.transformOrigin, value ] );
				if ( key === 'zIndex' ) trace.push( [ name, 'z', value ] );
				style[ key ] = value;
				return true;

			}
		} );
		element.remove = function () {

			trace.push( [ name, 'detach' ] );
			StubElement.prototype.remove.call( this );

		};
		object.onBeforeRender = () => {

			trace.push( [ name, 'before' ] );
			object.center.set( 0.25, 1 );
			object.rotation2D = 0.5;

		};
		object.onAfterRender = () => {

			trace.push( [ name, 'after', element.parentNode === renderer.domElement ] );
			if ( name === 'child' ) parent.renderOrder = 1;

		};
		return object;

	}

	const parent = label( 'parent' );
	const child = label( 'child' );
	child.renderOrder = 0.5;
	parent.add( child );
	scene.add( parent );
	renderer.render( scene, camera );
	child.layers.set( 1 );
	renderer.render( scene, camera );
	renderer.sortObjects = false;
	parent.visible = false;
	renderer.render( scene, camera );
	scene.remove( parent );
	return trace;

}

const scenarios = {
	lifecycle: lifecycle(),
	perspective_hierarchy: perspectiveHierarchy(),
	hidden_ancestors: hiddenAncestors(),
	layers: layers(),
	frustum_bounds: frustumBounds(),
	ordering: ordering(),
	sort_objects_false: sortObjectsFalse(),
	orthographic: orthographic(),
	auto_update_and_parented_camera: autoUpdateAndParentedCamera(),
	scaled_camera: scaledCamera(),
};

fs.mkdirSync( path.dirname( fixture ), { recursive: true } );
fs.writeFileSync( fixture, JSON.stringify( scenarios, null, 2 ) + '\n' );
