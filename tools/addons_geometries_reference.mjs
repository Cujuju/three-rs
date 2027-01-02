// Runs three.js' `examples/jsm/geometries` and `GeometryUtils` for
// `tests/addons_geometries.rs`, which repeats each case in the same order.
//
//   node tools/addons_geometries_reference.mjs <three.js checkout>
import {
	THREE, load, geometry, vector, randomSource, randomVector, times, print
} from './addons_reference_lib.mjs';

const { BoxGeometry, Euler, Mesh, SphereGeometry, Vector3 } = THREE;
const { ConvexGeometry } = await load( 'examples/jsm/geometries/ConvexGeometry.js' );
const { DecalGeometry } = await load( 'examples/jsm/geometries/DecalGeometry.js' );
const { ParametricGeometry } = await load( 'examples/jsm/geometries/ParametricGeometry.js' );
const functions = await load( 'examples/jsm/geometries/ParametricFunctions.js' );
const { hilbert2D, hilbert3D, gosper } = await load( 'examples/jsm/utils/GeometryUtils.js' );

function convex() {

	const random = randomSource( 11 );
	return [ 4, 20, 100 ].map( n => geometry( new ConvexGeometry( times( n, () => randomVector( random, 2 ) ) ) ) );

}

function decals() {

	const sphere = new Mesh( new SphereGeometry( 1, 16, 12 ) );
	sphere.position.set( 0.5, 0, - 0.25 );
	sphere.rotation.set( 0.3, 0.2, 0.1 );
	sphere.scale.set( 1, 2, 1 );
	const bare = new Mesh( new BoxGeometry( 2, 2, 2, 2, 2, 2 ).toNonIndexed() );
	bare.geometry.deleteAttribute( 'normal' );
	for ( const mesh of [ sphere, bare ] ) mesh.updateMatrixWorld();

	const at = ( mesh, position, rotation, size ) => geometry( new DecalGeometry(
		mesh, new Vector3( ...position ), new Euler( ...rotation ), new Vector3( ...size )
	) );
	return [
		at( sphere, [ 1.5, 0, 0 ], [ 0, 1.2, 0.4 ], [ 0.8, 0.6, 1 ] ),
		at( sphere, [ 0.5, 0, 0 ], [ 0, 0, 0 ], [ 10, 10, 10 ] ),
		at( bare, [ 0, 1, 0 ], [ - 1.5, 0, 0.3 ], [ 1, 1.5, 0.5 ] ),
		at( bare, [ 9, 9, 9 ], [ 0, 0, 0 ], [ 1, 1, 1 ] ),
	];

}

const FUNCTIONS = [ 'klein', 'plane', 'mobius', 'mobius3d' ];

const parametric = () => [
	geometry( new ParametricGeometry() ),
	...FUNCTIONS.map( name => geometry( new ParametricGeometry( functions[ name ], 7, 5 ) ) ),
];

const parametricFunctions = () => FUNCTIONS.map( name => times( 36, i => {

	const target = new Vector3();
	functions[ name ]( ( i % 6 ) / 5, Math.floor( i / 6 ) / 5, target );
	return vector( target );

} ) );

const curves = () => ( {
	hilbert2D: hilbert2D().map( vector ),
	hilbert2DDeep: hilbert2D( new Vector3( 1, 2, 3 ), 5, 3, 1, 2, 3, 0 ).map( vector ),
	hilbert3D: hilbert3D( new Vector3( 1, 2, 3 ), 5, 2 ).map( vector ),
	gosper: gosper( 2.5 ),
} );

print( {
	convex: convex(), decals: decals(), parametric: parametric(),
	parametricFunctions: parametricFunctions(), curves: curves(),
} );
