// Runs three.js' own `MathUtils` and `FrustumArray` under node and prints
// what they return, so that `tests/math_math_utils.rs` and
// `tests/math_frustum_array.rs` can assert the Rust ports do the same thing
// to the same inputs. Its output is committed as
// `tests/fixtures/math_core/three_r188.json`:
//
//   node tools/math_core_reference.mjs <three.js checkout> \
//     > tests/fixtures/math_core/three_r188.json
//
// It refuses to run against any checkout but r188, the revision the port
// follows. Nothing here renders, and nothing in the checkout is modified.

import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: math_core_reference.mjs <three.js checkout>' );
	process.exit( 2 );

}

const THREE = await import( pathToFileURL( path.resolve( threeDir, 'build/three.webgpu.js' ) ).href );
if ( THREE.REVISION !== '188' ) {

	console.error( `math_core_reference.mjs: three.js REVISION is '${ THREE.REVISION }', the port follows '188'` );
	process.exit( 1 );

}

const { MathUtils } = THREE;

function mathUtils() {

	const angles = [ [ 0.3, 0.7, - 1.1 ], [ Math.PI, Math.PI / 2, 0.25 ], [ - 2, 3, 4 ] ];
	const typed = {
		F32: [ Float32Array, [ 0.25, - 3.5 ] ],
		U32: [ Uint32Array, [ 0, 0.25, 1 ] ],
		U16: [ Uint16Array, [ 0, 0.25, 0.5, 1 ] ],
		U8: [ Uint8Array, [ 0, 0.25, 0.5, 1 ] ],
		U8Clamped: [ Uint8ClampedArray, [ 0, 0.25, 0.5, 1 ] ],
		I32: [ Int32Array, [ - 1, - 0.25, 0.5, 1 ] ],
		I16: [ Int16Array, [ - 1, - 0.25, 0.5, 1 ] ],
		I8: [ Int8Array, [ - 1, - 0.25, 0.5, 1 ] ],
	};

	return {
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

process.stdout.write( JSON.stringify( {
	revision: THREE.REVISION,
	math_utils: mathUtils(),
	frustum_array: frustumArray(),
}, null, '\t' ) + '\n' );
