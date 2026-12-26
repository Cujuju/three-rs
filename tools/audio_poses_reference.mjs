// Runs three.js' own `AudioListener` and `PositionalAudio` under node with a
// stubbed `AudioContext` and prints the world-space poses they send to Web
// Audio, so `tests/audio_poses.rs` can verify the pose extraction documented in
// `docs/scene-graph.md#positional-audio-poses`.
//
//   node tools/audio_poses_reference.mjs <three.js checkout>

import path from 'node:path';
import { pathToFileURL } from 'node:url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: audio_poses_reference.mjs <three.js checkout>' );
	process.exit( 2 );

}

const load = file => import( pathToFileURL( path.resolve( threeDir, file ) ) );
const {
	AudioContext,
	AudioListener,
	Group,
	PerspectiveCamera,
	PositionalAudio,
	REVISION,
	Scene,
} = await load( 'src/Three.Core.js' );

if ( REVISION !== '187dev' ) {

	console.error( `audio_poses_reference.mjs: three.js REVISION is '${ REVISION }', the port follows '187dev'` );
	process.exit( 1 );

}

const noopNode = () => ( { connect() {}, disconnect() {} } );

function makeStubContext() {

	const recorded = {
		listener: { position: null, forward: null, up: null },
		panner: { position: null, orientation: null },
	};

	const context = {
		currentTime: 0,
		destination: noopNode(),
		listener: {
			setPosition( x, y, z ) {

				recorded.listener.position = [ x, y, z ];

			},
			setOrientation( fx, fy, fz, ux, uy, uz ) {

				recorded.listener.forward = [ fx, fy, fz ];
				recorded.listener.up = [ ux, uy, uz ];

			},
		},
		createGain() {

			return { gain: { value: 1, setTargetAtTime() {} }, connect() {}, disconnect() {} };

		},
		createPanner() {

			return {
				panningModel: 'HRTF',
				connect() {},
				disconnect() {},
				setPosition( x, y, z ) {

					recorded.panner.position = [ x, y, z ];

				},
				setOrientation( x, y, z ) {

					recorded.panner.orientation = [ x, y, z ];

				},
			};

		},
	};

	return { context, recorded };

}

// Rig and speaker-mount scales: uniform, non-uniform, negative.
const SCALES = [
	[[ 2, 2, 2 ], [ 1.5, 1.5, 1.5 ]],
	[[ 3, 1, 1 ], [ 1, 2, 0.5 ]],
	[[ - 1, 1, 1 ], [ 1, 1, - 2 ]],
];

function runScene( [ rigScale, mountScale ], listenerOffset ) {

	const { context, recorded } = makeStubContext();
	AudioContext.setContext( context );

	const scene = new Scene();

	const rig = new Group();
	rig.position.set( 1.5, - 0.5, 2.0 );
	rig.rotation.set( 0.2, 0.7, - 0.15 );
	rig.scale.set( ...rigScale );

	const camera = new PerspectiveCamera( 60, 16 / 9, 0.1, 100 );
	camera.position.set( 0.0, 1.7, 0.25 );
	camera.rotation.set( - 0.35, 0.45, 0.1 );
	rig.add( camera );

	const listener = new AudioListener();
	if ( listenerOffset ) {

		listener.position.set( 0.1, - 0.05, - 0.2 );
		listener.rotation.set( 0.05, - 0.25, 0.12 );

	}

	camera.add( listener );
	scene.add( rig );

	const speakerMount = new Group();
	speakerMount.position.set( - 3.0, 1.25, - 4.5 );
	speakerMount.rotation.set( - 0.4, 1.1, 0.25 );
	speakerMount.scale.set( ...mountScale );

	const sound = new PositionalAudio( listener );
	sound.position.set( 0.5, - 0.75, 1.2 );
	sound.rotation.set( 0.3, - 0.6, 0.5 );
	sound.isPlaying = true;
	speakerMount.add( sound );
	scene.add( speakerMount );

	scene.updateMatrixWorld();

	return recorded;

}

const cases = SCALES.map( scales => {

	const child = runScene( scales, true );
	return {
		camera_listener: runScene( scales, false ).listener,
		child_listener: child.listener,
		source: child.panner,
	};

} );

process.stdout.write( JSON.stringify( { revision: REVISION, cases } ) + '\n' );
