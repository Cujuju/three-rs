// Dumps three.js' own WGSL for the probes `tests/nodes_tsl_accessors.rs`
// checks, without a browser: three's real `WebGPURenderer` and
// `WGSLNodeBuilder` run under node on a recording stand-in for the GPU device.
//
//   THREE_JS_DIR=... node tools/tsl_accessors_reference.mjs [OUT_DIR]
//
// The control probe repeats one `tools/dump-webgpu.mjs` captured from
// Chrome, so the stand-in is checked against a real browser dump.

import { mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const three = process.env.THREE_JS_DIR || join( homedir(), 'src/vendor/three.js' );
const root = join( dirname( fileURLToPath( import.meta.url ) ), '..' );
const outDir = resolve( process.argv[ 2 ] || join( root, 'tests/fixtures/tsl_accessors' ) );

const modules = [];

// Any method returns another recorder; only shader modules are kept.
const gpuObject = ( props = {} ) => new Proxy( function () {}, {
	get: ( _, key ) => key in props ? props[ key ] : ( key === 'then' || typeof key === 'symbol' ) ? undefined : () => gpuObject(),
	set: ( _, key, value ) => ( props[ key ] = value, true )
} );

const limits = { maxUniformBufferBindingSize: 65536, maxStorageBufferBindingSize: 134217728 };

const device = gpuObject( {
	features: new Set( [ 'subgroups' ] ),
	limits,
	lost: new Promise( () => {} ),
	queue: gpuObject(),
	createShaderModule: ( { label, code } ) => ( modules.push( { label, code } ), gpuObject() ),
	createBuffer: ( { size } ) => gpuObject( { size, getMappedRange: () => new ArrayBuffer( size ) } ),
	createTexture: ( d ) => gpuObject( { width: d.size.width, height: d.size.height, depthOrArrayLayers: d.size.depthOrArrayLayers || 1, format: d.format } ),
	popErrorScope: async () => null
} );

const context = gpuObject( { getCurrentTexture: () => gpuObject( { width: 800, height: 500 } ) } );
const canvas = { width: 800, height: 500, style: {}, getContext: () => context, addEventListener() {}, removeEventListener() {}, setAttribute() {} };

globalThis.self = globalThis;
Object.defineProperty( globalThis, 'navigator', { configurable: true, value: { userAgent: 'node', gpu: { getPreferredCanvasFormat: () => 'bgra8unorm' } } } );
globalThis.GPURenderBundleEncoder = class {};
globalThis.requestAnimationFrame = () => 0;
globalThis.cancelAnimationFrame = () => {};
globalThis.GPUTextureUsage = { COPY_SRC: 1, COPY_DST: 2, TEXTURE_BINDING: 4, STORAGE_BINDING: 8, RENDER_ATTACHMENT: 16 };
globalThis.GPUBufferUsage = { MAP_READ: 1, MAP_WRITE: 2, COPY_SRC: 4, COPY_DST: 8, INDEX: 16, VERTEX: 32, UNIFORM: 64, STORAGE: 128, INDIRECT: 256, QUERY_RESOLVE: 512 };

const THREE = await import( pathToFileURL( join( three, 'build/three.webgpu.js' ) ) );
const T = THREE.TSL;
if ( THREE.REVISION !== '188' ) throw new Error( `the fixtures are r188's, not r${ THREE.REVISION }'s` );
const { Fn, cameraIndex, cameraViewport, bitangentViewFrame, float, globalId, instancedArray, instanceIndex, localId, storageBarrier, tangentViewFrame, uniform, vec4, varyingProperty } = T;

const renderer = new THREE.WebGPURenderer( { canvas, context, device } );
await renderer.init();

const plane = () => new THREE.PlaneGeometry( 0.5, 0.5 );
const camera = () => {

	const c = new THREE.PerspectiveCamera( 50, 1.6, 0.1, 100 );
	c.position.z = 10;
	return c;

};

mkdirSync( outDir, { recursive: true } );

function save( name, stages ) {

	for ( const [ suffix, prefix ] of stages ) {

		const found = modules.filter( ( m ) => m.label === `${ prefix }_${ name }` );
		if ( found.length > 1 ) throw new Error( `${ name }: ${ found.length } ${ prefix } modules` );
		if ( found.length === 0 ) {

			// Three shares one module between programs whose WGSL is the same.
			console.log( `${ name }: its ${ prefix } module repeats an earlier probe's` );
			continue;

		}

		writeFileSync( join( outDir, `${ name }${ suffix }.wgsl` ), found[ 0 ].code );

	}

	modules.length = 0;

}

function material( name, fragmentNode, configure = () => {}, { mesh = null, view = camera(), vertex = false } = {} ) {

	const m = new THREE.MeshBasicNodeMaterial();
	m.name = name;
	m.fragmentNode = fragmentNode;
	configure( m );
	const object = mesh ? mesh( m ) : new THREE.Mesh( plane(), m );
	object.frustumCulled = false;
	const scene = new THREE.Scene();
	scene.add( object );
	modules.length = 0;
	renderer.render( scene, view );
	save( name, vertex ? [ [ '', 'fragment' ], [ '.vertex', 'vertex' ] ] : [ [ '', 'fragment' ] ] );

}

function compute( name, build, count = 64 ) {

	modules.length = 0;
	renderer.compute( Fn( build )().compute( count ).setName( name ) );
	save( name, [ [ '.compute', 'compute' ] ] );

}

function arrayCamera() {

	const views = [ 0, 1 ].map( ( i ) => {

		const c = camera();
		c.viewport = new THREE.Vector4( i * 400, 0, 400, 500 );
		return c;

	} );
	const c = new THREE.ArrayCamera( views );
	c.position.z = 10;
	return c;

}

// The control, repeated from `tests/fixtures/tsl_batch`.
material( 'set_name', vec4( T.setName( uniform( 0.5 ), 'myValue' ), T.label( uniform( 0.25 ), 'otherValue' ), uniform( 0.75 ), 1 ) );
material( 'tangent_view_frame', vec4( tangentViewFrame, 1 ) );
material( 'bitangent_view_frame', vec4( bitangentViewFrame, 1 ) );
material( 'view_frames', vec4( tangentViewFrame.add( bitangentViewFrame ), 1 ) );
material( 'camera_index', vec4( float( cameraIndex ), 0, 0, 1 ) );
material( 'camera_index_array', vec4( float( cameraIndex ), 0, 0, 1 ), undefined, { vertex: true, view: arrayCamera() } );
material( 'camera_viewport', vec4( cameraViewport.xy, cameraViewport.zw ) );
material( 'camera_viewport_array', vec4( cameraViewport.xy, cameraViewport.zw ), undefined, { view: arrayCamera() } );
material( 'batch_indirect_index', vec4( float( varyingProperty( 'uint', 'vBatchIndirectId' ) ), 0, 0, 1 ), undefined, { mesh: ( m ) => {

	const b = new THREE.BatchedMesh( 2, 16, 24, m );
	const id = b.addGeometry( plane() );
	b.addInstance( id );
	b.addInstance( id );
	return b;

} } );

compute( 'global_id', () => {

	instancedArray( 64, 'uint' ).element( instanceIndex ).assign( globalId.x.add( globalId.y ).add( globalId.z ) );

} );
compute( 'local_id', () => {

	instancedArray( 64, 'uint' ).element( instanceIndex ).assign( localId.x.add( localId.y ).add( localId.z ) );

} );
compute( 'storage_barrier', () => {

	const out = instancedArray( 64, 'uint' );
	out.element( instanceIndex ).assign( instanceIndex );
	storageBarrier();

} );

console.log( `wrote ${ outDir }` );
process.exit( 0 );
