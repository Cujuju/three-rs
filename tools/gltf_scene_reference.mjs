// The scene three.js's GLTFLoader builds from the glTF JSON on stdin: names,
// types, transforms, userData, geometries, materials, lights and cameras, and the names of the
// animation tracks, for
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
const { WebGPUCoordinateSystem } = await import( pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href );

// Node lacks it; FileLoader reports `data:` buffers with one.
globalThis.ProgressEvent ??= class extends Event {};

const chunks = [];
for await ( const chunk of process.stdin ) chunks.push( chunk );
const input = Buffer.concat( chunks ).toString( 'utf8' );

const loader = new GLTFLoader();
const gltf = await new Promise( ( resolve, reject ) => {
	loader.parse( input, '', resolve, reject );
} );

// Numbers the geometries in the order the scene meets them.
const geometries = [];

function serializeGeometry( geometry ) {
	if ( ! geometries.includes( geometry ) ) geometries.push( geometry );
	const list = ( attributes, map ) => Object.fromEntries( Object.entries( attributes ).map( ( [ name, value ] ) => [ name, map( value ) ] ) );
	return {
		id: geometries.indexOf( geometry ),
		index: geometry.index ? Array.from( geometry.index.array ) : null,
		attributes: list( geometry.attributes, serializeAttribute ),
		morphAttributes: list( geometry.morphAttributes, ( targets ) => targets.map( serializeAttribute ) ),
	};
}

// Lines and meshes share one basic material in three-rs.
const MATERIAL_KINDS = { LineBasicMaterial: 'Basic', MeshBasicMaterial: 'Basic', PointsMaterial: 'Points', MeshStandardMaterial: 'Standard' };

function serializeMaterial( material ) {
	const lit = material.isMeshStandardMaterial === true;
	return {
		kind: MATERIAL_KINDS[ material.type ],
		color: material.color.toArray(),
		opacity: material.opacity,
		transparent: material.transparent,
		side: material.side,
		alphaTest: material.alphaTest,
		vertexColors: material.vertexColors,
		flatShading: lit ? material.flatShading : null,
		roughness: lit ? material.roughness : null,
		metalness: lit ? material.metalness : null,
		normalScaleY: lit ? material.normalScale.y : null,
		sizeAttenuation: material.isPointsMaterial ? material.sizeAttenuation : null,
	};
}

function serializeAttribute( attribute ) {
	const components = [];
	for ( let i = 0; i < attribute.count; i ++ ) {
		for ( let j = 0; j < attribute.itemSize; j ++ ) components.push( attribute.getComponent( i, j ) );
	}
	return { itemSize: attribute.itemSize, instanced: attribute.isInstancedBufferAttribute === true, components };
}

// The `vec3` the shader reads of each instance colour.
function serializeColors( attribute ) {
	const components = [];
	for ( let i = 0; i < attribute.count; i ++ ) components.push( attribute.getX( i ), attribute.getY( i ), attribute.getZ( i ) );
	return components.map( Math.fround );
}

function serializeNode( obj ) {
	const out = {
		// three-rs gives an InstancedMesh a type of its own
		type: obj.isInstancedMesh ? 'InstancedMesh' : obj.type,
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
	if ( obj.geometry ) out.geometry = serializeGeometry( obj.geometry );
	if ( obj.material ) out.material = serializeMaterial( obj.material );
	if ( obj.morphTargetInfluences ) out.morphTargetInfluences = obj.morphTargetInfluences;
	if ( obj.isInstancedMesh ) {
		const matrices = [];
		for ( let i = 0; i < obj.count; i ++ ) matrices.push( Array.from( obj.instanceMatrix.array.slice( i * 16, i * 16 + 16 ) ) );
		out.instances = { matrices, color: obj.instanceColor ? serializeColors( obj.instanceColor ) : null };
	}
	if ( obj.isCamera ) out.camera = serializeCamera( obj );
	return out;
}

// The matrix a renderer on WebGPU gives the camera.
function serializeCamera( camera ) {
	camera.coordinateSystem = WebGPUCoordinateSystem;
	camera.updateProjectionMatrix();
	return {
		name: camera.name,
		near: camera.near,
		far: camera.far,
		projection: camera.projectionMatrix.toArray(),
		perspective: camera.isPerspectiveCamera ? [ camera.fov, camera.aspect ] : null,
		orthographic: camera.isOrthographicCamera ? [ camera.left, camera.right, camera.top, camera.bottom ] : null,
	};
}

console.log( JSON.stringify( {
	scene: serializeNode( gltf.scene ),
	cameras: gltf.cameras.map( serializeCamera ),
	tracks: gltf.animations.map( ( clip ) => clip.tracks.map( ( track ) => track.name ) ),
} ) );
