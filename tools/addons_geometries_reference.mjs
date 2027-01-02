// Runs three.js' `examples/jsm/geometries` for `tests/addons_geometries.rs`,
// which repeats each case in the same order.
//
//   node tools/addons_geometries_reference.mjs <three.js checkout>
import { load, geometry, randomSource, randomVector, times, print } from './addons_reference_lib.mjs';

const { ConvexGeometry } = await load( 'examples/jsm/geometries/ConvexGeometry.js' );

function convex() {

	const random = randomSource( 11 );
	return [ 4, 20, 100 ].map( n => geometry( new ConvexGeometry( times( n, () => randomVector( random, 2 ) ) ) ) );

}

print( { convex: convex() } );
