// Runs three.js' `examples/jsm/geometries`, `GeometryUtils` and
// `ConvexObjectBreaker` for `tests/addons_geometries.rs`, which repeats each
// case in the same order.
import {
	THREE, load, geometry, vector, randomSource, randomVector, times, print
} from './addons_reference_lib.mjs';

const { BoxGeometry, Euler, Mesh, MeshBasicMaterial, Plane, SphereGeometry, Vector3 } = THREE;
const { ConvexGeometry } = await load( 'examples/jsm/geometries/ConvexGeometry.js' );
const { DecalGeometry } = await load( 'examples/jsm/geometries/DecalGeometry.js' );
const { LoftGeometry } = await load( 'examples/jsm/geometries/LoftGeometry.js' );
const { ParametricGeometry } = await load( 'examples/jsm/geometries/ParametricGeometry.js' );
const functions = await load( 'examples/jsm/geometries/ParametricFunctions.js' );
const { hilbert2D, hilbert3D, gosper } = await load( 'examples/jsm/utils/GeometryUtils.js' );
const { ConvexObjectBreaker } = await load( 'examples/jsm/misc/ConvexObjectBreaker.js' );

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

function lofts() {

	const ring = ( n, z, r, sign = 1 ) => times( n, i => {

		const angle = sign * i / n * 2 * Math.PI;
		return new Vector3( r * Math.cos( angle ), r * Math.sin( angle ), z );

	} );
	const tube = [ ring( 6, 0, 1 ), ring( 6, 1, 0.5 ), ring( 6, 2, 1.5 ) ];
	const cases = {
		closed: [ tube ],
		open: [ tube, { closed: false } ],
		capped: [ tube, { capStart: true, capEnd: true } ],
		reversed: [ [ ring( 5, 0, 1, - 1 ), ring( 5, 1, 2, - 1 ) ], { capStart: true, capEnd: true } ],
		openCapped: [ tube, { closed: false, capStart: true, capEnd: true } ],
		single: [ [ ring( 4, 0, 1 ) ] ],
		uneven: [ [ ring( 4, 0, 1 ), ring( 5, 1, 1 ) ] ],
	};
	const result = {};
	for ( const [ name, args ] of Object.entries( cases ) ) result[ name ] = geometry( new LoftGeometry( ...args ) );
	return result;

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

function pieces() {

	const breaker = new ConvexObjectBreaker();
	const block = () => {

		const mesh = new Mesh( new BoxGeometry( 3, 2, 4 ), new MeshBasicMaterial() );
		mesh.position.set( 1, 2, - 1 );
		breaker.prepareBreakableObject( mesh, 10, new Vector3( 1, 0, 2 ), new Vector3( 0, 3, 0 ), true );
		return mesh;

	};
	const pieceState = mesh => ( {
		quaternion: mesh.quaternion.toArray(),
		mass: mesh.userData.mass,
		velocity: vector( mesh.userData.velocity ),
		angularVelocity: vector( mesh.userData.angularVelocity ),
		breakable: mesh.userData.breakable,
	} );
	const piece = mesh => mesh ? {
		...pieceState( mesh ), geometry: geometry( mesh.geometry ), position: vector( mesh.position ),
	} : null;
	const cut = ( normal, constant ) => {

		const mesh = block();
		mesh.quaternion.set( 0.2, 0.4, 0.4, 0.8 );
		const output = {};
		const count = breaker.cutByPlane( mesh, new Plane( new Vector3( ...normal ).normalize(), constant ), output );
		return { count, object1: piece( output.object1 ), object2: piece( output.object2 ) };

	};
	// Each cut appends its two output slots, even when one is empty.
	const impact = random => {

		const mesh = block();
		const slots = [ mesh ];
		const planes = [];
		const nativeRandom = Math.random;
		const cutByPlane = breaker.cutByPlane;
		breaker.cutByPlane = ( parent, plane, output ) => {

			// Decimal strings round-trip the plane exactly even with a lossy JSON number parser.
			planes.push( [ slots.indexOf( parent ), [ ...plane.normal.toArray(), plane.constant ].map( String ) ] );
			// UUIDs generated by the cut must not consume fracture decisions.
			Math.random = nativeRandom;
			const count = cutByPlane.call( breaker, parent, plane, output );
			slots.push( output.object1, output.object2 );
			Math.random = random;
			return count;

		};
		Math.random = random;
		try {

			const debris = breaker.subdivideByImpact( mesh, new Vector3( 1.3, 3, - 0.8 ), new Vector3( 0, 1, 0 ), 2, 2 );
			return { planes, leaves: debris.map( part => slots.indexOf( part ) ), debris };

		} finally {

			Math.random = nativeRandom;
			breaker.cutByPlane = cutByPlane;

		}

	};
	const impacts = times( 8, i => impact( randomSource( 12 + i ) ) );
	return {
		cuts: [ cut( [ 1, 0, 0 ], - 1 ), cut( [ 1, 1, 1 ], - 1.5 ), cut( [ 0, 1, 0 ], 50 ) ],
		midpoint: impact( () => 0.5 ).debris.map( piece ),
		impacts: impacts.map( i => i.debris.map( pieceState ) ),
		replay: impacts.map( ( { planes, leaves, debris } ) => ( { planes, leaves, pieces: debris.map( piece ) } ) ),
	};

}

const { replay, ...fractures } = pieces();
print( {
	convex: convex(), decals: decals(), lofts: lofts(), parametric: parametric(),
	parametricFunctions: parametricFunctions(), curves: curves(), pieces: fractures, replay,
} );
