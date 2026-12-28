// Runs three.js' own controls classes under node through scripted input and
// writes the script and what it did to `tests/fixtures/controls/<control>.json`,
// which `tests/addons_controls` replays the Rust ports against.
//
//   node tools/controls_reference.mjs [three.js checkout] [output directory]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixtures; the Rust test passes a scratch directory instead, to
// check that the fixtures are still what three.js does.
//
// A fixture is `{ "<scenario>": { "setup": {…}, "steps": [ [ op, args, state ], … ] } }`.
// The scripts live only here: the Rust side reads each `op` and `args` and
// makes the same call. `state` holds the fields that changed since the step
// before. The scripts are in `tools/controls_reference/`.
//
// # The DOM
//
// `dom.mjs` stubs the element, document and window as event targets, so
// `connect()` and `disconnect()` register and remove real listeners, and an
// event reaches a handler only if three.js is listening for it. The element
// sits at a non-zero page offset; `x` and `y` in the scripts are relative to
// it, which is what the Rust ports take.
//
// The classes import from the bare specifier `'three'`, which node cannot
// resolve out of a checkout, so each file is copied to a temporary directory
// with it rewritten to the checkout's own ES build. Nothing in the checkout is
// modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

import { runScenario } from './controls_reference/run.mjs';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const outDir = process.argv[ 3 ] || path.join( here, '../tests/fixtures/controls' );

const CONTROLS = {
	orbit: 'OrbitControls',
	map: 'MapControls',
	trackball: 'TrackballControls',
	drag: 'DragControls',
	pointer_lock: 'PointerLockControls',
	fly: 'FlyControls',
	arcball: 'ArcballControls'
};

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixtures are three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-controls-' ) );
for ( const file of Object.values( CONTROLS ) ) {

	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm/controls', `${ file }.js` ), 'utf8' )
		.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.writeFileSync( path.join( temporary, `${ file }.js` ), source );

}

fs.writeFileSync( path.join( temporary, 'package.json' ), '{ "type": "module" }' );

// A fresh copy of the module each time: `DragControls` and others keep state
// in module variables, which one scenario would pass on to the next.
let copies = 0;
async function load( file ) {

	const url = pathToFileURL( path.join( temporary, `${ file }.js` ) ).href;
	return ( await import( `${ url }?copy=${ copies ++ }` ) )[ file ];

}

// One step per line, so a diff of a regenerated fixture reads step by step.
function format( scenarios ) {

	const blocks = Object.entries( scenarios ).map( ( [ name, { setup, steps } ] ) =>
		`\t${ JSON.stringify( name ) }: { "setup": ${ JSON.stringify( setup ) }, "steps": [\n${ steps.map( ( s ) => `\t\t${ JSON.stringify( s ) }` ).join( ',\n' ) }\n\t] }`
	);
	return `{\n${ blocks.join( ',\n' ) }\n}\n`;

}

fs.mkdirSync( outDir, { recursive: true } );
for ( const [ control, file ] of Object.entries( CONTROLS ) ) {

	const { scenarios } = await import( `./controls_reference/${ control }.mjs` );
	const recorded = {};
	for ( const [ name, { setup = {}, steps } ] of Object.entries( scenarios ) ) {

		try {

			recorded[ name ] = { setup, steps: runScenario( THREE, await load( file ), control, setup, steps ) };

		} catch ( error ) {

			throw new Error( `${ control } / ${ name } failed`, { cause: error } );

		}

	}

	fs.writeFileSync( path.join( outDir, `${ control }.json` ), format( recorded ) );

}

fs.rmSync( temporary, { recursive: true, force: true } );
console.log( `wrote ${ Object.keys( CONTROLS ).length } fixtures to ${ outDir }` );
