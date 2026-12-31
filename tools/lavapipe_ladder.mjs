#!/usr/bin/env node
// The e2e ladder (tests/e2e) on lavapipe, Mesa's software Vulkan driver (#18).
//
//   node tools/lavapipe_ladder.mjs pages [<test>...]
//       every test but `steady_frame_builds_nothing`, or the ones named
//   node tools/lavapipe_ladder.mjs steady
//       that one, which draws every page three times and takes as long as the
//       rest together
//
// The harness holds a lock around each page, so test threads do not overlap;
// this runs each test in a process of its own, JOBS at a time (default: one
// less than the CPUs).
//
// A test fails the gate unless
//   - tests/lavapipe_ladder.skip lists it and it misses on pixels, or
//   - it is `#[ignore]`d: three itself misses that page's reference, so its
//     pixel count is reported and nothing more.
// A listed page that passes also fails the gate, so the list stays true.
//
// Writes each test's output and summary.json to target/lavapipe-ladder/<part>/, and
// a table to GitHub's job summary when there is one.

import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const STEADY = 'steady_frame_builds_nothing';

function die( message ) {

	console.error( message );
	process.exit( 2 );

}

const [ part, ...named ] = process.argv.slice( 2 );
if ( part !== 'pages' && part !== 'steady' ) die( 'usage: node tools/lavapipe_ladder.mjs pages [<test>...] | steady' );

const outDir = path.join( root, 'target/lavapipe-ladder', part );
const jobs = Number( process.env.JOBS ) || Math.max( 1, os.availableParallelism() - 1 );

/** Builds tests/e2e and returns its binary. */
function build() {

	const messages = execFileSync( 'cargo', [ 'test', '-p', 'three-rs', '--test', 'e2e', '--no-run', '--message-format=json' ],
		{ cwd: root, encoding: 'utf8', maxBuffer: 1 << 28, stdio: [ 'ignore', 'pipe', 'inherit' ] } );
	const binaries = messages.split( '\n' ).filter( Boolean ).map( ( line ) => JSON.parse( line ) )
		.filter( ( m ) => m.reason === 'compiler-artifact' && m.target.name === 'e2e' && m.executable );
	if ( binaries.length !== 1 ) die( `expected one e2e binary, cargo reported ${binaries.length}` );
	return binaries[ 0 ].executable;

}

function list( binary, ...args ) {

	return execFileSync( binary, [ '--list', ...args ], { cwd: root, encoding: 'utf8' } )
		.split( '\n' ).filter( ( line ) => line.endsWith( ': test' ) ).map( ( line ) => line.slice( 0, - ': test'.length ) );

}

/** tests/lavapipe_ladder.skip: `<test>  <reason>` per line, `#` comments. */
function skipList() {

	const skip = new Map();
	for ( const line of fs.readFileSync( path.join( root, 'tests/lavapipe_ladder.skip' ), 'utf8' ).split( '\n' ) ) {

		if ( ! line.trim() || line.startsWith( '#' ) ) continue;
		const [ name, ...reason ] = line.trim().split( /\s+/ );
		if ( ! reason.length ) die( `tests/lavapipe_ladder.skip gives no reason for ${name}` );
		skip.set( name, reason.join( ' ' ) );

	}

	return skip;

}

function run( binary, name ) {

	return new Promise( ( resolve, reject ) => {

		const started = Date.now();
		const log = path.join( outDir, `${name.replaceAll( '::', '.' )}.log` );
		const fd = fs.openSync( log, 'w' );
		const child = spawn( binary, [ '--exact', name, '--include-ignored', '--nocapture' ], {
			cwd: root,
			env: { ...process.env, THREE_RS_ADAPTER_NAME: 'llvmpipe' },
			stdio: [ 'ignore', fd, fd ],
		} );
		child.on( 'error', reject );
		child.on( 'close', ( code ) => {

			fs.closeSync( fd );
			const output = fs.readFileSync( log, 'utf8' );
			const compared = [ ...output.matchAll( /^compare: .*num_different_pixels: (\d+),.*pass: (true|false)/gm ) ];
			resolve( {
				name,
				passed: code === 0,
				// The comparison that failed, or else the last one.
				pixels: compared.length ? Number( ( compared.find( ( m ) => m[ 2 ] === 'false' ) ?? compared.at( - 1 ) )[ 1 ] ) : null,
				missed: compared.some( ( m ) => m[ 2 ] === 'false' ),
				driver: output.match( /driver_info: "([^"]*)"/ )?.[ 1 ] ?? null,
				seconds: ( Date.now() - started ) / 1000,
				log,
			} );

		} );

	} );

}

/** Whether the gate accepts a result, and what to call it. */
function verdict( row ) {

	const pixels = row.pixels === null ? 'no comparison' : `${row.pixels} pixels`;
	if ( row.ignored ) return { ok: true, text: `ignored, ${row.passed ? 'passes: ' : ''}${pixels}` };
	if ( row.reason !== null ) {

		if ( row.passed ) return { ok: false, text: `FAIL: passes (${pixels}), remove it from tests/lavapipe_ladder.skip` };
		if ( ! row.missed ) return { ok: false, text: 'FAIL: listed as a pixel miss, but failed for another reason' };
		return { ok: true, text: `known miss, ${pixels}` };

	}

	return row.passed ? { ok: true, text: 'pass' } : { ok: false, text: row.missed ? `FAIL: ${pixels}` : 'FAIL' };

}

const binary = build();
const all = list( binary );
const ignored = new Set( list( binary, '--ignored' ) );
const skip = skipList();

for ( const name of skip.keys() ) {

	if ( ! all.includes( name ) ) die( `tests/lavapipe_ladder.skip names ${name}, which is not a test in tests/e2e` );
	if ( ignored.has( name ) ) die( `tests/lavapipe_ladder.skip names ${name}, which is #[ignore]d already` );

}

for ( const name of [ STEADY, ...named ] ) if ( ! all.includes( name ) ) die( `no test ${name} in tests/e2e` );

const queue = part === 'steady' ? [ STEADY ] : named.length ? named : all.filter( ( name ) => name !== STEADY );
fs.rmSync( outDir, { recursive: true, force: true } );
fs.mkdirSync( outDir, { recursive: true } );

const rows = [];
const pending = [ ...queue ];
await Promise.all( Array.from( { length: jobs }, async () => {

	while ( pending.length ) {

		const row = await run( binary, pending.shift() );
		row.ignored = ignored.has( row.name );
		row.reason = skip.get( row.name ) ?? null;
		Object.assign( row, verdict( row ) );
		rows.push( row );
		console.log( `[${rows.length}/${queue.length}] ${row.name}: ${row.text} (${row.seconds.toFixed( 1 )} s)` );
		if ( ! row.ok ) console.log( fs.readFileSync( row.log, 'utf8' ).split( '\n' ).slice( - 40 ).join( '\n' ) );

	}

} ) );

rows.sort( ( a, b ) => a.name.localeCompare( b.name ) );
fs.writeFileSync( path.join( outDir, 'summary.json' ), JSON.stringify( rows, null, '\t' ) );

const failed = rows.filter( ( row ) => ! row.ok );
const count = ( test ) => rows.filter( test ).length;
const lines = [
	`${count( ( r ) => r.text === 'pass' )} of ${count( ( r ) => ! r.ignored )} pass on ${rows.find( ( r ) => r.driver )?.driver ?? 'an unknown driver'}; ` +
	`${count( ( r ) => r.reason !== null && r.ok )} known misses, ${failed.length} failures, ${count( ( r ) => r.ignored )} ignored pages reported.`,
];
const notable = rows.filter( ( row ) => row.text !== 'pass' ).sort( ( a, b ) => a.ok - b.ok );
if ( notable.length ) lines.push( '', '| test | result |', '|---|---|', ...notable.map( ( row ) => `| \`${row.name}\` | ${row.text} |` ) );

console.log( `\n${lines[ 0 ]}` );
for ( const row of failed ) console.log( `${row.name}: ${row.text}` );
if ( process.env.GITHUB_STEP_SUMMARY ) fs.appendFileSync( process.env.GITHUB_STEP_SUMMARY, `## Lavapipe ladder: ${part}\n\n${lines.join( '\n' )}\n` );

process.exit( failed.length ? 1 : 0 );
