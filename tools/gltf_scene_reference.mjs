// The scene three.js's GLTFLoader builds from the glTF JSON on stdin: names,
// types, transforms, userData and light parameters, for
// tests/support/gltf_scene.rs.

import path from 'node:path';
import { pathToFileURL } from 'node:url';

const threeDir = process.argv[2];
if ( ! threeDir ) {
	console.error( 'usage: node tools/gltf_scene_reference.mjs <three.js dir>' );
	process.exit( 2 );
}

const loaderUrl = pathToFileURL( path.join( threeDir, 'examples/jsm/loaders/GLTFLoader.js' ) ).href;
const { GLTFLoader } = await import( loaderUrl );

// Node lacks it; FileLoader reports `data:` buffers with one.
globalThis.ProgressEvent ??= class extends Event {};

const chunks = [];
for await ( const chunk of process.stdin ) chunks.push( chunk );
const input = Buffer.concat( chunks ).toString( 'utf8' );

const loader = new GLTFLoader();
const gltf = await new Promise( ( resolve, reject ) => {
	loader.parse( input, '', resolve, reject );
} );

function serializeNode( obj ) {
	const out = {
		type: obj.type,
		name: obj.name,
		position: obj.position.toArray(),
		quaternion: obj.quaternion.toArray(),
		scale: obj.scale.toArray(),
		userData: obj.userData,
		children: obj.children.map( serializeNode ),
	};
	if ( obj.isLight ) {
		out.light = {
			color: [ obj.color.r, obj.color.g, obj.color.b ],
			intensity: obj.intensity,
			distance: obj.distance ?? 0,
			angle: obj.angle ?? null,
			penumbra: obj.penumbra ?? null,
			targetPosition: obj.target ? obj.target.position.toArray() : null,
			targetIsChild: obj.target ? obj.children.includes( obj.target ) : null,
		};
	}
	return out;
}

console.log( JSON.stringify( serializeNode( gltf.scene ) ) );
