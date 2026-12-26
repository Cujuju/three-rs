// Runs three.js' own `GLTFLoader`, `AnimationMixer`, `KeyframeTrack` and
// `AnimationUtils` under node over a GLB passed on stdin, so that
// `tests/gltf_cubicspline.rs` can assert the Rust port produces the exact same
// CUBICSPLINE samples and track-operation results.
//
//   node tools/gltf_cubicspline_reference.mjs <three.js checkout>
//
// Reads one JSON object from stdin:
//   { "glb": "<base64>", "times": [ ... ] }
//
// Prints one JSON object:
//   { "clips": [ { "name", "duration", "tracks": [ ... ], "mixer": [ ... ] } ],
//     "ops": { "clone": ..., "trim": ..., "scale": ..., "optimize": ...,
//              "subclip": ..., "additiveStart": ..., "additiveEnd": ... } }
//
// `GLTFLoader` imports from the bare specifier `'three'`, which node cannot
// resolve out of a checkout, so it (and the two utils it imports) are copied
// to a temporary directory with that specifier rewritten to the checkout's
// own ES build. Nothing in the checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: gltf_cubicspline_reference.mjs <three.js checkout>' );
	process.exit( 2 );

}

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-cubicspline-' ) );
const copies = [
	'loaders/GLTFLoader.js',
	'utils/BufferGeometryUtils.js',
	'utils/SkeletonUtils.js',
];
for ( const file of copies ) {

	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm', file ), 'utf8' )
		.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( file ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, file ), source );

}

const { GLTFLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/GLTFLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const input = JSON.parse( fs.readFileSync( 0, 'utf8' ) );
const glbBytes = Buffer.from( input.glb, 'base64' );
const arrayBuffer = glbBytes.buffer.slice( glbBytes.byteOffset, glbBytes.byteOffset + glbBytes.byteLength );
const times = input.times;

const loader = new GLTFLoader();
const gltf = await loader.parseAsync( arrayBuffer, '' );

function sampleTrack( track, sampleTimes ) {

	const interpolant = track.createInterpolant( new Float64Array( track.getValueSize() / ( track.createInterpolant.isInterpolantFactoryMethodGLTFCubicSpline ? 3 : 1 ) ) );
	return sampleTimes.map( t => Array.from( interpolant.evaluate( t ) ) );

}

function describeTrack( track, sampleTimes ) {

	return {
		name: track.name,
		type: track.ValueTypeName,
		valueSize: track.getValueSize(),
		isCubicSpline: Boolean( track.createInterpolant.isInterpolantFactoryMethodGLTFCubicSpline ),
		times: Array.from( track.times ),
		values: Array.from( track.values ),
		samples: sampleTrack( track, sampleTimes ),
	};

}

function sampleMixer( scene, clip, sampleTimes ) {

	const root = scene.clone( true );
	const mixer = new THREE.AnimationMixer( root );
	const action = mixer.clipAction( clip );
	action.setLoop( THREE.LoopOnce, 1 );
	action.clampWhenFinished = true;
	action.play();

	const nodes = [];
	root.traverse( obj => {

		if ( obj.name ) nodes.push( obj );

	} );

	return sampleTimes.map( t => {

		mixer.setTime( t );
		const state = {};
		for ( const obj of nodes ) {

			state[ obj.name ] = {
				position: obj.position.toArray(),
				quaternion: obj.quaternion.toArray(),
				scale: obj.scale.toArray(),
				morphTargetInfluences: obj.morphTargetInfluences ? Array.from( obj.morphTargetInfluences ) : [],
			};

		}

		return { t, state };

	} );

}

const clips = gltf.animations.map( clip => ( {
	name: clip.name,
	duration: clip.duration,
	tracks: clip.tracks.map( track => describeTrack( track, times ) ),
	mixer: sampleMixer( gltf.scene, clip, input.mixerTimes ),
} ) );

// Track operations on clip 0 and clip 1 (if present).
const mainClip = gltf.animations[ 0 ];
const clonedTracks = mainClip.tracks.map( t => describeTrack( t.clone(), times ) );
const trimmedTracks = mainClip.tracks.map( t => {

	const c = t.clone().trim( 0.5, 1.5 );
	return describeTrack( c, times );

} );
const scaledTracks = mainClip.tracks.map( t => {

	const c = t.clone().scale( 2.0 );
	return describeTrack( c, times.map( x => x * 2.0 ) );

} );
const optimizedClip = ( gltf.animations[ 1 ] || mainClip ).clone().optimize();
const optimizedTracks = optimizedClip.tracks.map( t => describeTrack( t, times ) );

const sub = THREE.AnimationUtils.subclip( mainClip, 'sub', 15, 76, 30 );
const subclipTracks = sub.tracks.map( t => describeTrack( t, times ) );

const addStart = mainClip.clone();
THREE.AnimationUtils.makeClipAdditive( addStart, 0, addStart, 30 );
const additiveStartTracks = addStart.tracks.map( t => describeTrack( t, times ) );

const addEnd = mainClip.clone();
THREE.AnimationUtils.makeClipAdditive( addEnd, 120, addEnd, 30 );
const additiveEndTracks = addEnd.tracks.map( t => describeTrack( t, times ) );

const output = {
	clips,
	ops: {
		clone: clonedTracks,
		trim: trimmedTracks,
		scale: scaledTracks,
		optimize: optimizedTracks,
		subclip: { duration: sub.duration, tracks: subclipTracks },
		additiveStart: additiveStartTracks,
		additiveEnd: additiveEndTracks,
	},
};

process.stdout.write( JSON.stringify( output ), () => process.exit( 0 ) );
await new Promise( () => {} );
