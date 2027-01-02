// Runs one of three.js' own controls classes under node through scripted
// input, and prints the script with what the class did, which
// `tests/addons_controls` replays on the Rust port.
//
//   node tools/controls_reference.mjs <three.js checkout> <control>
//
// It prints `{ "<scenario>": { "setup": {…}, "steps": [ [ op, args, state ], … ] } }`.
// The scripts, in `tools/controls_reference/<control>.mjs`, live only here: the
// Rust side reads each `op` and `args` and makes the same call. `state` holds
// the fields that changed since the step before.
//
// # The DOM
//
// `dom.mjs` stubs the element, document and window as event targets, so
// `connect()` registers real listeners, and an event reaches a handler only if
// three.js is listening for it. The element sits at a non-zero page offset; `x`
// and `y` in the scripts are relative to it, which is what the ports take.
//
// The classes import the bare specifier `three`, which resolves to the
// checkout's own build.

import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { runScenario } from './controls_reference/run.mjs';

const CONTROLS = {
	orbit: 'OrbitControls',
	map: 'MapControls',
	trackball: 'TrackballControls',
	pointer_lock: 'PointerLockControls',
	drag: 'DragControls',
	arcball: 'ArcballControls'
};

const [ threeDir, control ] = process.argv.slice( 2 );
const url = ( file ) => pathToFileURL( path.resolve( threeDir, file ) ).href;
const THREE = await import( url( 'build/three.module.js' ) );
const { scenarios } = await import( `./controls_reference/${ control }.mjs` );

const recorded = {};
let copies = 0;
for ( const [ name, { setup = {}, steps } ] of Object.entries( scenarios ) ) {

	// A fresh copy of the module each time: some classes keep state in module
	// variables, which one scenario would pass on to the next.
	const file = CONTROLS[ control ];
	const Class = ( await import( `${ url( `examples/jsm/controls/${ file }.js` ) }?copy=${ copies ++ }` ) )[ file ];
	try {

		recorded[ name ] = { setup, steps: runScenario( THREE, Class, control, setup, steps ) };

	} catch ( error ) {

		throw new Error( `${ control } / ${ name } failed`, { cause: error } );

	}

}

process.stdout.write( JSON.stringify( recorded ) );
