// Runs three.js' own loaders under node and prints what they do, for
// `tests/loaders_core.rs` to hold the Rust ports to. Its output is committed:
//
//   node tools/loaders_reference.mjs <three.js checkout> \
//     > tests/fixtures/loaders/three_r187dev.json
//
// It prints the inputs beside the results, so the test shares them:
//
//   * `resolve_url`, `extract_url_base`: `[ ...arguments, result ]`.
//   * `blob_keys`: `[ key, whether Cache.add() keeps it ]`.
//   * `files`: the bytes the scenarios load.
//   * `events`: per scenario, every `LoadingManager` callback in order, and
//     whether each load called `onLoad` or `onError`.
//   * `tex_data`: `[ texData, the DataTexture's settings ]`.
//   * `geometry`: a `BufferGeometryLoader` input and what it set.
//   * `clips`: an `AnimationLoader` input and `AnimationClip.toJSON()`s.
//
// `fetch`, `Request`, `ProgressEvent` and `document` are stand-ins that serve `files`.

import * as path from 'path';
import { registerHooks } from 'module';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: loaders_reference.mjs <three.js checkout>' );
	process.exit( 2 );

}

const url = file => pathToFileURL( path.join( threeDir, file ) ).href;
registerHooks( {
	resolve: ( specifier, context, next ) => specifier === 'three' ? { url: url( 'src/Three.js' ), format: 'module', shortCircuit: true } : next( specifier, context ),
} );

const THREE = await import( 'three' );
if ( THREE.REVISION !== '187dev' ) {

	console.error( `loaders_reference.mjs: three.js REVISION is '${ THREE.REVISION }', the port follows '187dev'` );
	process.exit( 1 );

}

const addon = async name => ( await import( url( `examples/jsm/loaders/${ name }.js` ) ) )[ name ];
const [ FontLoader, HDRLoader, HDRCubeTextureLoader, LUTCubeLoader, OBJLoader ] = await Promise.all(
	[ 'FontLoader', 'HDRLoader', 'HDRCubeTextureLoader', 'LUTCubeLoader', 'OBJLoader' ].map( addon ) );

// Loaders report failures here too.
console.error = console.warn = () => {};

// URLs

const resolve_url = [
	[ '', 'https://example.com/a/' ],
	[ 'b.bin', '' ],
	[ 'b.bin', 'https://example.com/a/' ],
	[ 'b.bin', './models/' ],
	[ '../b.bin', 'models/' ],
	[ '/b.bin', 'https://example.com/a/' ],
	[ '/b.bin', 'HTTP://example.com' ],
	[ '/b.bin', 'https:///a/' ],
	[ '/b.bin', 'models/' ],
	[ '//cdn/b.bin', 'https://example.com/a/' ],
	[ 'HTTPS://example.org/b.bin', 'models/' ],
	[ 'ftp://example.org/b.bin', 'models/' ],
	[ 'data:,x', 'models/' ],
	[ 'DATA:image/png;base64,AA', 'models/' ],
	[ 'data:nocomma', 'models/' ],
	[ 'data:,x\ny', 'models/' ],
	[ 'blob:abc', 'models/' ],
	[ 'Blob:', 'models/' ],
].map( args => [ ...args, THREE.LoaderUtils.resolveURL( ...args ) ] );

const extract_url_base = [ '/path/to/model.glb', 'model.glb', '/model.glb', '', 'a/b/', 'https://example.com/m.glb' ]
	.map( value => [ value, THREE.LoaderUtils.extractUrlBase( value ) ] );

THREE.Cache.enabled = true;
const blob_keys = [ 'file:a.bin', 'file:blob:abc', 'image:BLOB:http://localhost/1', 'blob:abc', 'file: blob:x', 'file:x/blob:y', 'plain', 'blob' ].map( key => {

	THREE.Cache.add( key, 1 );
	return [ key, THREE.Cache.get( key ) === 1 ];

} );
THREE.Cache.clear();
THREE.Cache.enabled = false;

// Files

const clip = {
	name: 'spin', duration: 2, uuid: 'clip-uuid', blendMode: 2500, userData: '{"a":1}',
	tracks: [ { name: '.position', type: 'vector', times: [ 0, 2 ], values: [ 0, 0, 0, 1, 2, 3 ] } ],
};
const bytes = text => [ ...Buffer.from( text ) ];
const hdr = [ ...bytes( '#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 1\n' ), 128, 64, 32, 129 ];
const png = [ ...Buffer.from( 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==', 'base64' ) ];
const files = {
	'clips.json': bytes( JSON.stringify( [ clip ] ) ),
	'bad.json': bytes( '{ not json' ),
	'geometry.json': bytes( JSON.stringify( { data: { attributes: {} } } ) ),
	'model.obj': bytes( 'v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n' ),
	'bad.cube': bytes( 'TITLE "no size"\n' ),
	'image.hdr': hdr,
	'bad.hdr': bytes( 'not radiance\n' ),
	'image.png': png,
	'bad.png': bytes( 'not an image' ),
};

const served = value => files[ value.replace( /^dir\//, '' ) ];

globalThis.Request = class {

	constructor( url, options ) {

		Object.assign( this, options, { url } );

	}

};
globalThis.fetch = async request => {

	const file = served( request.url );
	await null; // The caller runs on first, and may abort.
	if ( request.signal.aborted ) throw request.signal.reason;
	return new Response( file ? Uint8Array.from( file ) : null, { status: file ? 200 : 404 } );

};
globalThis.ProgressEvent = class {};
globalThis.document = {
	createElementNS: () => {

		const listeners = {};
		return {
			width: 1, height: 1, complete: true,
			addEventListener: ( type, listener ) => listeners[ type ] = listener,
			removeEventListener: () => {},
			set src( value ) {

				const file = served( value );
				setTimeout( () => listeners[ file && file[ 0 ] === 0x89 ? 'load' : 'error' ].call( this, new Error( value ) ) );

			},
		};

	},
};

// Events: [ loader, urls, options ]. A cube loader takes six faces in one load.

const numbered = ( face, i ) => face.replace( '.', `.${ i }.` );
const six = ( face, last = numbered( face, 5 ) ) => [ [ face, ...[ 1, 2, 3, 4 ].map( i => numbered( face, i ) ), last ] ];
for ( const name of [ 'image.png', 'image.hdr' ] ) for ( let i = 1; i < 6; i ++ ) files[ numbered( name, i ) ] = files[ name ];

const loaders = { AnimationLoader: THREE.AnimationLoader, BufferGeometryLoader: THREE.BufferGeometryLoader, CubeTextureLoader: THREE.CubeTextureLoader, TextureLoader: THREE.TextureLoader, FontLoader, HDRLoader, HDRCubeTextureLoader, LUTCubeLoader, OBJLoader };
const scenarios = [
	[ 'AnimationLoader', [ 'clips.json' ] ],
	[ 'AnimationLoader', [ 'missing.json' ] ],
	[ 'AnimationLoader', [ 'bad.json' ] ],
	[ 'AnimationLoader', [ 'clips.json', 'clips.json' ] ],
	[ 'AnimationLoader', [ 'clips.json', 'clips.json' ], { cache: true } ],
	[ 'AnimationLoader', [ 'renamed.json', 'bad.json' ], { modifier: [ 'renamed', 'clips' ] } ],
	[ 'AnimationLoader', [ 'clips.json', 'clips.json' ], { abort: 'start' } ],
	[ 'BufferGeometryLoader', [ 'geometry.json' ] ],
	[ 'BufferGeometryLoader', [ 'bad.json' ] ],
	[ 'FontLoader', [ 'bad.json' ] ],
	[ 'OBJLoader', [ 'model.obj' ] ],
	[ 'LUTCubeLoader', [ 'bad.cube' ] ],
	[ 'HDRLoader', [ 'image.hdr' ] ],
	[ 'HDRLoader', [ 'bad.hdr' ] ],
	[ 'TextureLoader', [ 'image.png' ] ],
	[ 'TextureLoader', [ 'bad.png' ] ],
	[ 'TextureLoader', [ 'missing.png' ] ],
	[ 'TextureLoader', [ 'image.png', 'image.png' ], { cache: true } ],
	[ 'CubeTextureLoader', six( 'image.png' ) ],
	[ 'CubeTextureLoader', six( 'image.png', 'missing.png' ) ],
	[ 'HDRCubeTextureLoader', six( 'image.hdr' ) ],
	[ 'HDRCubeTextureLoader', six( 'image.hdr', 'bad.hdr' ) ],
];

process.on( 'unhandledRejection', () => {} ); // FileLoader rethrows what onLoad throws.
const settle = () => new Promise( resolve => setTimeout( resolve, 20 ) );

const events = [];
for ( const [ name, urls, options = {} ] of scenarios ) {

	const log = [], results = [];
	const manager = new THREE.LoadingManager( () => log.push( [ 'load' ] ), ( ...args ) => log.push( [ 'progress', ...args ] ), url => log.push( [ 'error', url ] ) );
	let aborted = false;
	manager.onStart = ( ...args ) => {

		log.push( [ 'start', ...args ] );
		if ( options.abort === 'start' && ! aborted ) {

			aborted = true;
			manager.abort();

		}

	};
	if ( options.modifier ) manager.setURLModifier( url => url.replace( ...options.modifier ) );
	THREE.Cache.enabled = options.cache === true;
	for ( const url of urls ) {

		let result = 'unreported';
		new loaders[ name ]( manager ).setPath( 'dir/' ).load( url, () => result = 'loaded', undefined, () => result = 'failed' );
		await settle();
		results.push( result );

	}

	THREE.Cache.clear();
	THREE.Cache.enabled = false;
	events.push( { loader: name, urls, options, log, results } );

}

// DataTextureLoader

const texel = { width: 1, height: 1 };
const tex_data = [
	{},
	{ wrapS: THREE.RepeatWrapping, wrapT: THREE.MirroredRepeatWrapping, magFilter: THREE.NearestFilter, minFilter: THREE.NearestFilter, anisotropy: 4 },
	{ colorSpace: THREE.LinearSRGBColorSpace, flipY: true, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter },
	{ mipmaps: true, minFilter: THREE.NearestFilter },
	{ mipmaps: true, mipmapCount: 1 },
	{ mipmapCount: 1, minFilter: THREE.NearestFilter },
].map( input => {

	class Loader extends THREE.DataTextureLoader {

		parse( buffer ) {

			const data = { ...texel, ...input, data: buffer };
			if ( input.mipmaps ) data.mipmaps = [ { ...texel, data: buffer } ];
			return data;

		}

	}

	const t = new Loader().createDataTexture( new Uint8Array( [ 1, 2, 3, 4 ] ) );
	const { wrapS, wrapT, magFilter, minFilter, anisotropy, colorSpace, flipY, generateMipmaps } = t;
	return [ input, { wrapS, wrapT, magFilter, minFilter, anisotropy, colorSpace, flipY, generateMipmaps, mipmaps: t.mipmaps.length, data: [ ...t.image.data ] } ];

} );

// BufferGeometryLoader: what `toJSON()` writes for a geometry using every
// field, plus the legacy spelling of `groups`.

const source = new THREE.InstancedBufferGeometry();
source.name = 'named';
source.userData = { tag: [ 1, 'two' ] };
source.instanceCount = 3;
source.setIndex( [ 0, 1, 2 ] );
const position = new THREE.Float32BufferAttribute( [ 0, 0, 0, 1, 0, 0, 0, 1, 0 ], 3 );
position.name = 'points';
position.setUsage( THREE.DynamicDrawUsage );
source.setAttribute( 'position', position );
const ids = new THREE.InstancedBufferAttribute( new Int32Array( [ 1, 2 ] ), 1, false, 2 );
source.setAttribute( 'id', ids );
const interleaved = new THREE.InterleavedBuffer( new Float32Array( [ 0, 1, 2, 3, 4, 5 ] ), 2 );
interleaved.setUsage( THREE.StreamDrawUsage );
const view = new THREE.InterleavedBufferAttribute( interleaved, 2, 0 );
view.name = 'view';
source.setAttribute( 'uv', view );
source.addGroup( 0, 3, 1 );
source.addGroup( 0, Infinity );
source.boundingSphere = new THREE.Sphere( new THREE.Vector3( 1, 2, 3 ), 4 );

const json = JSON.parse( JSON.stringify( source ) );
json.data.attributes.id.gpuType = THREE.IntType;
const usageOf = a => ( a.data ?? a ).usage;
const describe = json => {

	const g = new THREE.BufferGeometryLoader().parse( json );
	return {
		name: g.name,
		userData: g.userData,
		instanceCount: g.isInstancedBufferGeometry ? String( g.instanceCount ) : null,
		index: [ ...g.index.array ],
		groups: g.groups.map( ( { start, count, materialIndex } ) => [ start, count ?? 0, materialIndex ] ),
		boundingSphere: g.boundingSphere && [ ...g.boundingSphere.center.toArray(), g.boundingSphere.radius ],
		attributes: Object.fromEntries( Object.entries( g.attributes ).map( ( [ key, a ] ) => [ key, {
			name: a.name, usage: usageOf( a ), gpuType: a.gpuType ?? THREE.FloatType, instanced: a.isInstancedBufferAttribute === true,
			items: Array.from( { length: a.count * a.itemSize }, ( _, i ) => a.getComponent( Math.floor( i / a.itemSize ), i % a.itemSize ) ),
		} ] ) ),
	};

};

const legacy = { data: { index: { type: 'Uint32Array', array: [ 0, 0, 0 ] }, attributes: {}, drawcalls: [ { start: 3, count: 6 } ], offsets: [ { start: 9, count: 9 } ] } };
const geometry = [ json, legacy ].map( json => [ json, describe( json ) ] );

const second = { ...clip, name: 'fps', fps: 2, uuid: 'other' };
const clips = { json: [ clip, second ], parsed: new THREE.AnimationLoader().parse( [ clip, second ] ).map( THREE.AnimationClip.toJSON ) };

console.log( JSON.stringify( { revision: THREE.REVISION, resolve_url, extract_url_base, blob_keys, files, events, tex_data, geometry, clips }, ( key, value ) => ArrayBuffer.isView( value ) ? [ ...value ] : value, '\t' ).replace( /\n\t{4,}/g, ' ' ).replace( /\n\t{3}([\]}])/g, ' $1' ) );
process.exit( 0 );
