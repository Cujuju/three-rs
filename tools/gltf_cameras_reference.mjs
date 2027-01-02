// Reference oracle for glTF camera loading in three.js r188 GLTFLoader.
// Reads a glTF JSON string from stdin and prints a JSON summary of gltf.cameras
// and scene camera nodes for comparison in tests/gltf_cameras.rs.

import path from 'node:path';
import { pathToFileURL } from 'node:url';

const threeDir = process.argv[2];
if ( ! threeDir ) {
	console.error( 'usage: node tools/gltf_cameras_reference.mjs <three.js dir>' );
	process.exit( 2 );
}

const loaderUrl = pathToFileURL( path.join( threeDir, 'examples/jsm/loaders/GLTFLoader.js' ) ).href;
const { GLTFLoader } = await import( loaderUrl );

const chunks = [];
for await ( const chunk of process.stdin ) chunks.push( chunk );
const input = Buffer.concat( chunks ).toString( 'utf8' );

const loader = new GLTFLoader();
const gltf = await new Promise( ( resolve, reject ) => {
	loader.parse( input, '', resolve, reject );
} );

gltf.scene.updateMatrixWorld( true );

function serializeCamera( cam ) {
	if ( ! cam ) return null;
	cam.updateMatrixWorld( true );
	const base = {
		type: cam.type,
		name: cam.name,
		position: cam.position.toArray(),
		userData: cam.userData,
		near: cam.near,
		far: cam.far,
		projectionMatrix: cam.projectionMatrix.toArray(),
		matrixWorldInverse: cam.matrixWorldInverse.toArray(),
	};
	if ( cam.isPerspectiveCamera ) {
		base.fov = cam.fov;
		base.aspect = cam.aspect;
	} else if ( cam.isOrthographicCamera ) {
		base.left = cam.left;
		base.right = cam.right;
		base.top = cam.top;
		base.bottom = cam.bottom;
	}
	return base;
}

console.log( JSON.stringify( {
	cameras: gltf.cameras.map( serializeCamera ),
} ) );
