// Runs three.js' own `GLTFLoader` (and optionally `AnimationMixer`) under node
// on a glTF JSON document read from stdin (or a file path) and prints every
// camera in `gltf.cameras`, every camera/light/morph node in `gltf.scene`
// (properties, names, `userData`, pivots, world matrices, target world positions,
// WebGPU projection matrices, morph target influences), and root/scene
// `userData`.
//
//   node tools/gltf_cameras_lights_reference.mjs <three.js checkout> [asset.gltf|glb|-] [--animate t1,t2,...]
//
// If no asset path (or `-`) is given, reads UTF-8 glTF JSON from stdin.
//
// The loader imports from the bare specifier `'three'`, which node cannot
// resolve out of a checkout, so GLTFLoader.js and its two utils are copied to
// a temporary directory with that specifier rewritten to the checkout's own
// ES build. Nothing in the checkout is modified.

import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { pathToFileURL } from 'node:url';

const args = process.argv.slice( 2 );
const threeDir = args[ 0 ];
if ( ! threeDir ) {

	console.error( 'usage: gltf_cameras_lights_reference.mjs <three.js checkout> [asset|-] [--animate t1,t2,...]' );
	process.exit( 2 );

}

let assetArg = '-';
let animateTimes = [];
for ( let i = 1; i < args.length; i ++ ) {

	if ( args[ i ] === '--animate' ) {

		const raw = args[ ++ i ] || '';
		animateTimes = raw.length > 0 ? raw.split( ',' ).map( Number ) : [];

	} else {

		assetArg = args[ i ];

	}

}

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-gltf-cam-light-' ) );
const copies = [
	'loaders/GLTFLoader.js',
	'utils/BufferGeometryUtils.js',
	'utils/SkeletonUtils.js',
];
for ( const file of copies ) {

	const extra = file === 'loaders/GLTFLoader.js' ? '\nexport { GLTFParser };\n' : '';
	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm', file ), 'utf8' )
		.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( file ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, file ), source + extra );

}

const { GLTFLoader, GLTFParser } = await import( pathToFileURL( path.join( temporary, 'loaders/GLTFLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

// Node has no `ProgressEvent`, which `FileLoader` constructs when reading
// `data:` URI buffers via `fetch`.
if ( typeof globalThis.ProgressEvent === 'undefined' ) {

	globalThis.ProgressEvent = class ProgressEvent {

		constructor( type, init = {} ) {

			Object.assign( this, { type, ...init } );

		}

	};

}

// Stub image decoding and Draco geometry decoding for assets that carry them
// (e.g. `IridescentDishWithOlives.glb`); this oracle checks cameras, lights,
// node transforms, morph weights, userData, and animations only.
GLTFParser.prototype.loadTexture = () => Promise.resolve( null );
const stubDracoLoader = {
	preload() {},
	decodeDracoFile( _buffer, onLoad ) {

		onLoad( new THREE.BufferGeometry() );

	},
};

let input;
if ( assetArg === '-' ) {

	input = fs.readFileSync( 0, 'utf8' );

} else {

	const bytes = fs.readFileSync( assetArg );
	input = bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength );

}

const loader = new GLTFLoader();
loader.setDRACOLoader( stubDracoLoader );
const gltf = await loader.parseAsync( input, '' );

function mat( m ) {

	return Array.from( m.elements );

}

function vec3( v ) {

	return [ v.x, v.y, v.z ];

}

function serializeCamera( cam ) {

	if ( ! cam ) return null;

	const webgpuCam = cam.clone();
	webgpuCam.coordinateSystem = THREE.WebGPUCoordinateSystem;
	webgpuCam.updateProjectionMatrix();

	const out = {
		type: cam.type,
		name: cam.name,
		has_parent: cam.parent !== null,
		parent_name: cam.parent ? cam.parent.name : null,
		near: cam.near,
		far: cam.far,
		zoom: cam.zoom,
		matrix_world: mat( cam.matrixWorld ),
		matrix_world_inverse: mat( cam.matrixWorldInverse ),
		projection_matrix_webgpu: mat( webgpuCam.projectionMatrix ),
		user_data: cam.userData,
	};

	if ( cam.isPerspectiveCamera ) {

		out.fov = cam.fov;
		out.aspect = cam.aspect;

	} else if ( cam.isOrthographicCamera ) {

		out.left = cam.left;
		out.right = cam.right;
		out.top = cam.top;
		out.bottom = cam.bottom;

	}

	return out;

}

function serializeLight( light ) {

	const out = {
		type: light.type,
		name: light.name,
		parent_name: light.parent ? light.parent.name : null,
		color: [ light.color.r, light.color.g, light.color.b ],
		intensity: light.intensity,
		matrix_world: mat( light.matrixWorld ),
		world_position: vec3( new THREE.Vector3().setFromMatrixPosition( light.matrixWorld ) ),
		children_count: light.children.length,
		user_data: light.userData,
	};

	if ( light.isPointLight || light.isSpotLight ) {

		out.distance = light.distance;
		out.decay = light.decay;

	}

	if ( light.isSpotLight ) {

		out.angle = light.angle;
		out.penumbra = light.penumbra;

	}

	if ( light.isDirectionalLight || light.isSpotLight ) {

		out.target_local_position = vec3( light.target.position );
		out.target_is_child0 = light.children.length > 0 && light.target === light.children[ 0 ];
		if ( light.children.length > 0 ) {

			out.child0_local_position = vec3( light.children[ 0 ].position );
			out.child0_world_position = vec3(
				new THREE.Vector3().setFromMatrixPosition( light.children[ 0 ].matrixWorld )
			);

		}
		out.target_world_position = vec3(
			new THREE.Vector3().setFromMatrixPosition( light.target.matrixWorld )
		);

	}

	return out;

}

function snapshotScene( root ) {

	root.updateMatrixWorld( true );

	const sceneCameras = [];
	const sceneLights = [];
	const morphInfluences = [];
	const nodes = [];

	root.traverse( ( obj ) => {

		if ( obj.isCamera ) {

			obj.updateMatrixWorld();
			sceneCameras.push( serializeCamera( obj ) );

		}
		if ( obj.isLight ) {

			sceneLights.push( serializeLight( obj ) );

		}
		if ( obj.morphTargetInfluences && obj.morphTargetInfluences.length > 0 ) {

			morphInfluences.push( {
				name: obj.name,
				influences: Array.from( obj.morphTargetInfluences ),
			} );

		}
		nodes.push( {
			type: obj.type,
			name: obj.name,
			is_camera: Boolean( obj.isCamera ),
			is_light: Boolean( obj.isLight ),
			children_count: obj.children.length,
			position: vec3( obj.position ),
			pivot: obj.pivot ? vec3( obj.pivot ) : null,
			matrix_world: mat( obj.matrixWorld ),
			user_data: obj.userData,
		} );

	} );

	return {
		scene_cameras: sceneCameras,
		scene_lights: sceneLights,
		morph_influences: morphInfluences,
		nodes,
		scene_user_data: root.userData,
	};

}

function snapshot() {

	const scenes = gltf.scenes.map( snapshotScene );
	const primary = snapshotScene( gltf.scene );
	for ( const cam of gltf.cameras ) {

		if ( cam ) cam.updateMatrixWorld();

	}

	return {
		cameras: gltf.cameras.filter( Boolean ).map( serializeCamera ),
		scene_cameras: primary.scene_cameras,
		scene_lights: primary.scene_lights,
		morph_influences: primary.morph_influences,
		nodes: primary.nodes,
		scene_user_data: primary.scene_user_data,
		root_user_data: gltf.userData,
		scenes,
	};

}

const result = {
	initial: snapshot(),
	animated: [],
};

if ( animateTimes.length > 0 && gltf.animations.length > 0 ) {

	const mixer = new THREE.AnimationMixer( gltf.scene );
	const action = mixer.clipAction( gltf.animations[ 0 ] );
	action.play();
	let prev = 0;
	for ( const t of animateTimes ) {

		mixer.update( t - prev );
		prev = t;
		result.animated.push( { time: t, state: snapshot() } );

	}

}

console.log( JSON.stringify( result ) );
