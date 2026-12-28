// Runs three.js' own `MathUtils`, `FrustumArray` and `LOD` under node and
// prints what they return, so that `tests/math_math_utils.rs`,
// `tests/math_frustum_array.rs` and `tests/objects_lod.rs` can assert the Rust
// ports do the same thing to the same inputs. Its output is committed as
// `tests/fixtures/math_core/three_r187dev.json`:
//
//   node tools/math_core_reference.mjs <three.js checkout> \
//     > tests/fixtures/math_core/three_r187dev.json
//
// It refuses to run against any checkout but r187dev, the revision the port
// follows. Nothing here renders, and nothing in the checkout is modified.
//
// `Math.random` is the e2e harness' (`deterministic-injection.js`), restarted
// before each random section.

import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: math_core_reference.mjs <three.js checkout>' );
	process.exit( 2 );

}

const THREE = await import( pathToFileURL( path.join( threeDir, 'build/three.webgpu.js' ) ).href );
if ( THREE.REVISION !== '187dev' ) {

	console.error( `math_core_reference.mjs: three.js REVISION is '${ THREE.REVISION }', the port follows '187dev'` );
	process.exit( 1 );

}

const { MathUtils } = THREE;

let seed;
const restart = () => ( seed = Math.PI / 4 );
Math.random = () => {

	const x = Math.sin( seed ++ ) * 10000;
	return x - Math.floor( x );

};

const times = ( n, f ) => Array.from( { length: n }, ( _, i ) => f( i ) );
const section = ( f ) => ( restart(), f() );

function mathUtils() {

	// Keep Mulberry32's exact numerators through JSON decimal parsing.
	const numerator = value => value * 2 ** 32;
	const unseeded = times( 4, () => numerator( MathUtils.seededRandom() ) );
	const seeds = [ 0, 1, 42, 1234567, - 5, 2.75, 4294967295, 1e12 ];
	const angles = [ [ 0.3, 0.7, - 1.1 ], [ Math.PI, Math.PI / 2, 0.25 ], [ - 2, 3, 4 ] ];
	const typed = {
		F32: [ Float32Array, [ 0.25, - 3.5 ] ],
		U32: [ Uint32Array, [ 0, 0.25, 1 ] ],
		U16: [ Uint16Array, [ 0, 0.25, 0.5, 1 ] ],
		U8: [ Uint8Array, [ 0, 0.25, 0.5, 1 ] ],
		I32: [ Int32Array, [ - 1, - 0.25, 0.5, 1 ] ],
		I16: [ Int16Array, [ - 1, - 0.25, 0.5, 1 ] ],
		I8: [ Int8Array, [ - 1, - 0.25, 0.5, 1 ] ],
	};

	return {
		uuid: section( () => times( 8, () => MathUtils.generateUUID() ) ),
		// Decimal strings round-trip through Rust f64::from_str without JSON number conversion.
		random_draws: section( () => times( 16, () => String( Math.random() ) ) ),
		rand_int: section( () => times( 16, () => MathUtils.randInt( - 2, 6 ) ) ),
		rand_float: section( () => times( 16, () => MathUtils.randFloat( - 2, 6 ) ) ),
		rand_float_spread: section( () => times( 16, () => MathUtils.randFloatSpread( 3 ) ) ),
		seeded_random_unseeded: unseeded,
		seeded_random: seeds.map( ( s ) => ( {
			seed: s,
			values: [ MathUtils.seededRandom( s ), ...times( 4, () => MathUtils.seededRandom() ) ].map( numerator ),
		} ) ),
		proper_euler: [ 'XYX', 'YZY', 'ZXZ', 'XZX', 'YXY', 'ZYZ' ].flatMap( ( order ) =>
			angles.map( ( [ a, b, c ] ) => {

				const q = new THREE.Quaternion();
				MathUtils.setQuaternionFromProperEuler( q, a, b, c, order );
				return { order, angles: [ a, b, c ], quaternion: q.toArray() };

			} ) ),
		normalize: Object.entries( typed ).map( ( [ array, [ Type, values ] ] ) => {

			const normalized = values.map( ( v ) => MathUtils.normalize( v, new Type() ) );
			return {
				array, values, normalized,
				denormalized: normalized.map( ( v ) => MathUtils.denormalize( v, new Type() ) ),
			};

		} ),
	};

}

// Two cameras looking away from each other, so a target in either half is seen
// by exactly one of them and the sides by none.
function frustumArray() {

	const cameras = [ 0, Math.PI ].map( ( angle ) => {

		const camera = new THREE.PerspectiveCamera( 60, 1.5, 1, 50 );
		camera.rotation.y = angle;
		camera.updateMatrixWorld();
		return camera;

	} );
	const array = new THREE.FrustumArray().setFromArrayCamera( new THREE.ArrayCamera( cameras ) );
	const positions = [
		[ 0, 0, - 10 ], [ 0, 0, 10 ], [ 0, 0, 0 ], [ 20, 0, 0 ], [ 9, 0, 10 ], [ 9, 0, - 10 ],
		[ 0, 6.2, 10 ], [ 0, - 6.2, - 10 ], [ 0, 0, 50.5 ], [ 0, 0, - 60 ],
	];

	return positions.map( ( p ) => {

		const position = new THREE.Vector3( ...p );
		const mesh = new THREE.Mesh( new THREE.SphereGeometry( 1 ) );
		mesh.position.copy( position );
		mesh.updateMatrixWorld();
		const sprite = new THREE.Sprite();
		sprite.position.copy( position );
		sprite.updateMatrixWorld();
		return {
			position: p,
			point: array.containsPoint( position ),
			sphere: array.intersectsSphere( new THREE.Sphere( position, 1 ) ),
			box: array.intersectsBox( new THREE.Box3().setFromCenterAndSize( position, new THREE.Vector3( 2, 2, 2 ) ) ),
			object: array.intersectsObject( mesh ),
			sprite: array.intersectsSprite( sprite ),
		};

	} );

}

// Levels added out of order, one at a negative distance; `update()` walks the
// distance out and back so the hysteresis shows on the way in.
function lod() {

	const node = new THREE.LOD();
	node.position.set( 1, 2, 3 );
	const add = ( name, size, distance, hysteresis ) => {

		const mesh = new THREE.Mesh( new THREE.BoxGeometry( size, size, size ) );
		mesh.name = name;
		node.addLevel( mesh, distance, hysteresis );

	};

	add( 'low', 1, 50, 0.1 );
	add( 'high', 3, 0, 0 );
	add( 'mid', 2, - 20, 0.25 );
	node.updateMatrixWorld();

	const camera = new THREE.PerspectiveCamera();
	const updates = [ [ 5, 1 ], [ 19, 1 ], [ 20, 1 ], [ 16, 1 ], [ 14, 1 ], [ 49, 1 ], [ 50, 1 ], [ 46, 1 ], [ 44, 1 ], [ 100, 1 ], [ 100, 4 ], [ 100, 10 ] ]
		.map( ( [ distance, zoom ] ) => {

			camera.position.set( 1, 2, 3 + distance );
			camera.zoom = zoom;
			camera.updateMatrixWorld();
			node.update( camera );
			return {
				distance, zoom,
				current: node.getCurrentLevel(),
				visible: node.levels.map( ( level ) => level.object.visible ),
			};

		} );

	node.levels.forEach( ( level ) => ( level.object.visible = true ) );
	const raycasts = [ 10, 17, 30, 47, 80 ].map( ( distance ) => {

		const raycaster = new THREE.Raycaster( new THREE.Vector3( 1, 2, 3 + distance ), new THREE.Vector3( 0, 0, - 1 ) );
		const hits = ( recursive ) => raycaster.intersectObject( node, recursive )
			.map( ( hit ) => ( { name: hit.object.name, distance: hit.distance } ) );
		return { distance, own: hits( false ), recursive: hits( true ) };

	} );

	return {
		levels: node.levels.map( ( level ) => ( {
			name: level.object.name, distance: level.distance, hysteresis: level.hysteresis,
		} ) ),
		updates, raycasts,
	};

}

console.log( JSON.stringify( {
	revision: THREE.REVISION,
	math_utils: mathUtils(),
	frustum_array: frustumArray(),
	lod: lod(),
}, null, '\t' ) );
