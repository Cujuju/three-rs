// Runs three.js' own `SunLightShadow.updateMatrices()` under node and writes
// the cascades it fits, which `tests/lights_sun_light.rs` holds the Rust port
// to. Its output is committed as `tests/fixtures/sun_light/three_r188.json`:
//
//   node tools/sun_light_reference.mjs <three.js checkout> \
//     > tests/fixtures/sun_light/three_r188.json
//
// It prints `{ revision, scenarios: [ { name, steps } ] }`: a step is one
// `updateMatrices( light, camera )`, with the viewport, `( begin, end, fade
// start )`, camera planes, `matrixWorld`, `projectionMatrix` and shadow matrix
// of both cascades. The Rust test hard-codes the same scenarios, so a change
// to one side's is a change to both.
//
// Nothing here renders. The addon imports from the bare specifier `'three'`,
// which node cannot resolve out of a checkout, so it is copied to a temporary
// directory with that rewritten to the checkout's own ES build. Nothing in the
// checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.webgpu.js' ) ).href;
const THREE = await import( buildUrl );

if ( THREE.REVISION !== '188' ) throw new Error( `expected three.js r188, ${ threeDir } is r${ THREE.REVISION }` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-sun-' ) );
const source = fs
	.readFileSync( path.join( threeDir, 'examples/jsm/lights/SunLightShadow.js' ), 'utf8' )
	.replace( /from 'three'/g, `from '${ buildUrl }'` );
const file = path.join( temporary, 'SunLightShadow.mjs' );
fs.writeFileSync( file, source );
const { SunLightShadow } = await import( pathToFileURL( file ).href );

const numbers = ( value ) => value.toArray();

function step( shadow, position, camera ) {

	const light = new THREE.Object3D();
	light.position.set( ...position );
	light.updateMatrixWorld();

	shadow.camera.coordinateSystem = camera.coordinateSystem;
	shadow.updateMatrices( light, camera );

	return [ 0, 1 ].map( ( i ) => {

		const cascade = shadow.getCamera( i );
		return {
			viewport: numbers( shadow.getViewport( i ) ),
			data: numbers( shadow._cascadeData[ i ] ),
			planes: [ cascade.left, cascade.right, cascade.top, cascade.bottom, cascade.near, cascade.far ],
			matrixWorld: numbers( cascade.matrixWorld ),
			projection: numbers( cascade.projectionMatrix ),
			matrix: numbers( shadow.getMatrix( i ) )
		};

	} );

}

function view( camera, position, target ) {

	camera.coordinateSystem = THREE.WebGPUCoordinateSystem;
	camera.position.set( ...position );
	camera.lookAt( ...target );
	camera.updateProjectionMatrix();
	camera.updateMatrixWorld();
	return camera;

}

const scenarios = [];

{

	// `webgpu_instancing_morph`'s light and its camera at three times.
	const shadow = new SunLightShadow();
	shadow.mapSize.set( 2048, 2048 );
	shadow.camera.far = 10000;
	const camera = new THREE.PerspectiveCamera( 60, 1.6, 100, 10000 );
	const steps = [ 0, 1.5, 7 ].map( ( t ) => step( shadow, [ 200, 1000, 50 ], view(
		camera,
		[ Math.sin( t / 10 ) * 3000, 1500 + 1000 * Math.cos( t / 5 ), Math.cos( t / 10 ) * 3000 ],
		[ 0, 0, 0 ]
	) ) );
	scenarios.push( { name: 'instancing_morph', steps } );

}

{

	// Straight down, so the light's `up` is `( 0, 0, 1 )`; a wide filter, an
	// oblong map and a shadow range shorter than the view's.
	const shadow = new SunLightShadow();
	shadow.mapSize.set( 512, 256 );
	shadow.radius = 4.5;
	shadow.camera.near = 2;
	const camera = new THREE.PerspectiveCamera( 45, 1, 0.1, 2000 );
	scenarios.push( { name: 'overhead', steps: [ step( shadow, [ 0, 1, 0 ], view( camera, [ 3, 4, 5 ], [ - 1, 0, 2 ] ) ) ] } );

}

{

	const shadow = new SunLightShadow();
	const camera = new THREE.OrthographicCamera( - 8, 8, 5, - 5, 0, 60 );
	scenarios.push( { name: 'orthographic', steps: [ step( shadow, [ - 3, 2, 1 ], view( camera, [ 10, 6, - 4 ], [ 0, 1, 0 ] ) ) ] } );

}

process.stdout.write( JSON.stringify( { revision: THREE.REVISION, scenarios }, null, '\t' ) + '\n' );
