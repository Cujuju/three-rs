// Runs three.js' `examples/jsm/misc` for `tests/addons_misc.rs`, which repeats
// each case in the same order.
//
//   node tools/addons_misc_reference.mjs <three.js checkout>
import { THREE, load, randomSource, print } from './addons_reference_lib.mjs';

const { BoxGeometry, Curve, Group, Mesh, MeshBasicMaterial, Plane, Vector3 } = THREE;
const { Gyroscope } = await load( 'examples/jsm/misc/Gyroscope.js' );
const { ConvexObjectBreaker } = await load( 'examples/jsm/misc/ConvexObjectBreaker.js' );
const RollerCoaster = await load( 'examples/jsm/misc/RollerCoaster.js' );

// High enough in places for the lifters with two legs.
class Track extends Curve {

	getPoint( t, target = new Vector3() ) {

		const angle = t * Math.PI * 2;
		return target.set( Math.cos( angle ) * 20, 8 + Math.sin( angle * 2 ) * 4, Math.sin( angle ) * 30 );

	}

}

const arrays = geometry => Object.fromEntries( Object.entries( geometry.attributes ).map( ( [ name, { array } ] ) => [ name, Array.from( array ) ] ) );

function rollerCoaster() {

	const track = new Track();
	const ground = new Mesh( new BoxGeometry( 300, 1, 300 ), new MeshBasicMaterial() );
	ground.updateMatrixWorld( true );
	return {
		track: arrays( new RollerCoaster.RollerCoasterGeometry( track, 40 ) ),
		lifters: arrays( new RollerCoaster.RollerCoasterLiftersGeometry( track, 20 ) ),
		shadow: arrays( new RollerCoaster.RollerCoasterShadowGeometry( track, 20 ) ),
		sky: arrays( new RollerCoaster.SkyGeometry() ),
		trees: arrays( new RollerCoaster.TreesGeometry( ground ) )
	};

}

function gyroscope() {

	const parent = new Group();
	parent.position.set( 10, 2, - 3 );
	parent.rotation.set( 0.25, 0.5, 0.75 );
	parent.scale.setScalar( 2 );
	const gyroscope = new Gyroscope();
	gyroscope.position.set( 1, 2, 3 );
	gyroscope.rotation.set( 0.5, 0, 0 );
	parent.add( gyroscope );
	const child = new Group();
	child.position.set( 0, 1, 0 );
	gyroscope.add( child );
	const worlds = () => [ gyroscope, child ].map( object => object.matrixWorld.toArray() );
	parent.updateMatrixWorld();
	const first = worlds();
	parent.rotation.set( 0, 1, 0 );
	parent.updateMatrixWorld();
	return [ first, worlds() ];

}

function piece( object ) {

	const { mass, velocity, angularVelocity, breakable } = object.userData;
	return {
		at: object.position.toArray(),
		quaternion: object.quaternion.toArray(),
		...arrays( object.geometry ),
		mass, velocity: velocity.toArray(), angularVelocity: angularVelocity.toArray(), breakable
	};

}

function breaker() {

	const mesh = new Mesh( new BoxGeometry( 4, 3, 2 ), new MeshBasicMaterial() );
	mesh.position.set( 1, 2, 3 );
	mesh.rotation.set( 0, 0.5, 0 );
	const breaker = new ConvexObjectBreaker();
	breaker.prepareBreakableObject( mesh, 10, new Vector3( 1, 2, 3 ), new Vector3( 4, 5, 6 ), true );
	const cut = {};
	breaker.cutByPlane( mesh, new Plane( new Vector3( 1, 0.5, 0 ).normalize(), - 2 ), cut );
	const missed = {};
	breaker.cutByPlane( mesh, new Plane( new Vector3( 1, 0, 0 ), 50 ), missed );
	const debris = breaker.subdivideByImpact( mesh, new Vector3( 1, 2, 4 ), new Vector3( 0, 0, 1 ), 2, 2 );
	return {
		cut: [ piece( cut.object1 ), piece( cut.object2 ) ],
		missed: [ missed.object1, missed.object2 ].map( object => object ? piece( object ) : null ),
		debris: debris.map( piece )
	};

}

// Every new object draws a uuid from `Math.random()`. The port does not.
const random = randomSource( 5 );
Math.random = () => new Error().stack.includes( 'generateUUID' ) ? 0 : random();

print( { rollerCoaster: rollerCoaster(), gyroscope: gyroscope(), breaker: breaker() } );
