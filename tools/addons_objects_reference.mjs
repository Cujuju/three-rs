// Runs three.js' `examples/jsm/objects` for `tests/addons_objects.rs`, which
// repeats each case in the same order.
//
//   node tools/addons_objects_reference.mjs <three.js checkout>
import { THREE, load, randomSource, print } from './addons_reference_lib.mjs';

const { Color, Mesh, MeshBasicMaterial, BoxGeometry, Plane, Vector3, Vector4, Texture } = THREE;
const { MarchingCubes } = await load( 'examples/jsm/objects/MarchingCubes.js' );
const { ShadowMesh } = await load( 'examples/jsm/objects/ShadowMesh.js' );
const { GroundedSkybox } = await load( 'examples/jsm/objects/GroundedSkybox.js' );

// An overflow warns, which the test expects.
console.warn = () => {};

// Only what is drawn: three.js' arrays have room for `maxPolyCount`.
function surface( cubes ) {

	const { index, attributes, drawRange, boundingSphere } = cubes.geometry;
	const indices = Array.from( index.array.slice( 0, drawRange.count ) );
	const vertices = Math.max( - 1, ...indices ) + 1;
	const arrays = {};
	for ( const [ name, { array, itemSize } ] of Object.entries( attributes ) ) arrays[ name ] = Array.from( array.slice( 0, vertices * itemSize ) );
	return { index: indices, indexBytes: index.array.BYTES_PER_ELEMENT, arrays, radius: boundingSphere.radius };

}

function marchingCubes() {

	const material = new MeshBasicMaterial();
	const results = [];
	const record = cubes => {

		cubes.update();
		results.push( surface( cubes ) );

	};

	const cubes = new MarchingCubes( 20, material, true, true, 30000 );
	record( cubes );
	const random = randomSource( 3 );
	for ( let i = 0; i < 6; i ++ ) {

		const color = i % 2 ? new Color( random(), random(), random() ) : undefined;
		cubes.addBall( random(), random(), random(), 0.3 + random(), 12, color );

	}

	record( cubes );
	cubes.addBall( 0.5, 0.45, 0.55, - 0.4, 12, new Color( 1, 0, 0 ) );
	cubes.addBall( 0.5, 0.5, 0.5, 0, 12 );
	cubes.addBall( 0.5, 0.5, 0.5, 1, 0 );
	cubes.addBall( 4, 4, 4, 0.5, 12 );
	cubes.addPlaneX( 2, 12 );
	cubes.addPlaneY( 3, 10 );
	cubes.addPlaneZ( 1, 12 );
	cubes.addPlaneZ( - 1, 12 );
	record( cubes );
	cubes.blur( 0.4 );
	record( cubes );
	cubes.blur();
	cubes.isolation = 40;
	record( cubes );
	const field = Array.from( cubes.field );
	cubes.reset();
	record( cubes );

	// Every case of the tables, on a grid that is not cleared at its border.
	cubes.init( 24 );
	for ( let z = 0; z < 24; z ++ ) for ( let y = 0; y < 24; y ++ ) for ( let x = 0; x < 24; x ++ ) cubes.setCell( x, y, z, random() * 80 );
	record( cubes );
	cubes.init( 3 );
	cubes.addBall( 0.5, 0.5, 0.5, 1, 1 );
	record( cubes );

	// Too few triangles for the surface, then too few for one cell.
	for ( const count of [ 50, 1 ] ) {

		const small = new MarchingCubes( 16, material, false, false, count );
		small.addBall( 0.5, 0.5, 0.5, 1, 12 );
		record( small );

	}

	return { results, field };

}

function shadowMesh() {

	const mesh = new Mesh( new BoxGeometry(), new MeshBasicMaterial() );
	mesh.position.set( 1, 2, 3 );
	mesh.rotation.set( 0, Math.PI / 2, 0 );
	mesh.scale.set( 2, 1, 1 );
	mesh.updateMatrixWorld( true );
	const shadow = new ShadowMesh( mesh );
	shadow.update( new Plane( new Vector3( 0, 1, 0 ), 0.25 ), new Vector4( 4, 10, - 2, 1 ) );
	const { opacity, transparent, depthWrite, stencilWrite, stencilFunc, stencilRef, stencilZPass } = shadow.material;
	return {
		matrix: shadow.matrix.elements,
		material: [ opacity, transparent, depthWrite, stencilWrite, stencilFunc === THREE.EqualStencilFunc, stencilRef, stencilZPass === THREE.IncrementStencilOp ],
		culled: shadow.frustumCulled,
		autoUpdate: shadow.matrixAutoUpdate
	};

}

const skybox = new GroundedSkybox( new Texture(), 15, 100, 16 );

print( {
	marchingCubes: marchingCubes(),
	shadowMesh: shadowMesh(),
	groundedSkybox: {
		position: Array.from( skybox.geometry.attributes.position.array ),
		depthWrite: skybox.material.depthWrite
	}
} );
