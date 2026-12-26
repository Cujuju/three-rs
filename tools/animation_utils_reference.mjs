// Runs three.js' own `AnimationUtils.makeClipAdditive()` under node over
// quaternion track cases passed on stdin, so `tests/animation_animation_clip.rs`
// can verify the Rust port produces the same quaternion operand order.
//
//   node tools/animation_utils_reference.mjs <three.js checkout>
//
// Reads one JSON object from stdin:
//   { "cases": [ { "name", "target": { "times", "values" },
//                  "reference": { "times", "values" } | null,
//                  "referenceFrame", "fps" } ] }
//
// Prints one JSON object:
//   { "revision": "187dev", "cases": [ { "name", "values", "blendMode" } ] }

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: animation_utils_reference.mjs <three.js checkout>' );
	process.exit( 2 );

}

const load = file => import( pathToFileURL( path.resolve( threeDir, file ) ) );
const {
	AnimationClip,
	AnimationUtils,
	QuaternionKeyframeTrack,
	REVISION,
} = await load( 'src/Three.Core.js' );

if ( REVISION !== '187dev' ) {

	console.error( `animation_utils_reference.mjs: three.js REVISION is '${ REVISION }', the port follows '187dev'` );
	process.exit( 1 );

}

const input = JSON.parse( fs.readFileSync( 0, 'utf8' ) );

const cases = input.cases.map( entry => {

	const targetTrack = new QuaternionKeyframeTrack(
		'.quaternion',
		entry.target.times,
		entry.target.values
	);
	const targetClip = new AnimationClip( entry.name, - 1, [ targetTrack ] );

	let referenceClip = targetClip;
	if ( entry.reference !== null ) {

		const refTrack = new QuaternionKeyframeTrack(
			'.quaternion',
			entry.reference.times,
			entry.reference.values
		);
		referenceClip = new AnimationClip( `${ entry.name }_ref`, - 1, [ refTrack ] );

	}

	AnimationUtils.makeClipAdditive( targetClip, entry.referenceFrame, referenceClip, entry.fps );

	return {
		name: entry.name,
		values: Array.from( targetClip.tracks[ 0 ].values ),
		blendMode: targetClip.blendMode,
	};

} );

process.stdout.write( JSON.stringify( { revision: REVISION, cases } ) + '\n' );
