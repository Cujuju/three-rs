// Run three.js' own unwrapUVs() on small scenes and print what it makes of
// them, for tests/addons_unwrap_uvs.rs, which builds the same scenes:
//
//   node tools/unwrap_uvs_reference.mjs <three.js checkout> > tests/fixtures/unwrap_uvs.json
//
// The add-on imports `three`, which resolves to the checkout's own build.
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const root = path.resolve( process.argv[ 2 ] );
const load = file => import( pathToFileURL( path.join( root, file ) ) );
const THREE = await load( 'build/three.module.js' );
const { unwrapUVs } = await load( 'examples/jsm/utils/unwrapUVs.js' );

console.warn = console.error = () => {};

const words = array => Array.from( new Uint32Array( array.buffer, array.byteOffset, array.length ) );
const mesh = geometry => new THREE.Mesh( geometry );
const group = ( ...children ) => new THREE.Group().add( ...children );

function triangles( positions, index ) {

	const geometry = new THREE.BufferGeometry();
	geometry.setAttribute( 'position', new THREE.Float32BufferAttribute( positions, 3 ) );
	if ( index ) geometry.setIndex( index );
	return mesh( geometry );

}

const cases = [];

function check( name, object, options = {} ) {

	const result = unwrapUVs( object, options );
	cases.push( result === null ? { name, result: null } : {
		name,
		// a string, since serde_json rounds the last bit of a number
		density: String( result.texelsPerUnit ),
		charts: result.charts.map( c => [ c.x, c.y, c.width, c.height ] ),
		warnings: [ result.warnings.excludedFaces, result.warnings.tinyFaces, result.warnings.singleTriangleCharts ],
		meshes: result.meshes.map( m => ( {
			source: Array.from( m.sourceVertices ),
			faceCharts: Array.from( m.faceCharts ),
			index: Array.from( m.mesh.geometry.index.array ),
			uv: words( m.mesh.geometry.attributes[ result.attribute ].array )
		} ) )
	} );

}

// webgpu_baking_lightmap's Cornell box, with the page's options

function cornellBox() {

	const room = new THREE.Group();
	const add = ( geometry, position, rotation = [ 0, 0, 0 ] ) => {

		const object = mesh( geometry );
		object.position.set( ...position );
		object.rotation.set( ...rotation );
		room.add( object );

	};

	add( new THREE.PlaneGeometry( 6, 6 ), [ 0, 0, 0 ], [ - Math.PI / 2, 0, 0 ] );
	add( new THREE.PlaneGeometry( 6, 6 ), [ 0, 5, 0 ], [ Math.PI / 2, 0, 0 ] );
	add( new THREE.PlaneGeometry( 6, 5 ), [ 0, 2.5, - 3 ] );
	add( new THREE.PlaneGeometry( 6, 5 ), [ 0, 2.5, 3 ], [ 0, Math.PI, 0 ] );
	add( new THREE.PlaneGeometry( 6, 5 ), [ - 3, 2.5, 0 ], [ 0, Math.PI / 2, 0 ] );
	add( new THREE.PlaneGeometry( 6, 5 ), [ 3, 2.5, 0 ], [ 0, - Math.PI / 2, 0 ] );
	add( new THREE.BoxGeometry( 1.2, 2.5, 1.2 ), [ - 0.8, 1.25, - 0.8 ], [ 0, Math.PI / 8, 0 ] );
	add( new THREE.SphereGeometry( 0.65, 32, 32 ), [ 1, 0.65, 0.5 ] );
	return room;

}

check( 'cornell box', cornellBox(), { resolution: 1024, padding: 3 } );

// the scenes of test/unit/addons/utils/unwrapUVs.tests.js

{

	const nested = new THREE.Group(), geometry = new THREE.BoxGeometry();
	nested.rotation.set( 0.5, 0.3, 0.2 );
	nested.scale.set( 2, 0.7, 1.3 );
	for ( let i = 0; i < 3; i ++ ) {

		const object = mesh( geometry );
		object.position.set( i * 3, 0, 0 );
		object.scale.set( i === 0 ? - 1 : i + 1, 1, 2 );
		object.rotation.z = i * 0.2;
		nested.add( object );

	}

	check( 'nested', group( nested ) );

}

{

	const planes = [ 0.5, 1, 4 ].map( scale => {

		const object = mesh( new THREE.PlaneGeometry( 1, 1, 4, 4 ) );
		object.scale.set( scale, scale * 2, 1 );
		return object;

	} );
	check( 'fixed density', group( ...planes ), { resolution: 512, texelsPerUnit: 16 } );

}

check( 'sphere normal', mesh( new THREE.SphereGeometry( 1, 16, 8 ) ), { mode: 'normal' } );
check( 'torus lightmap', mesh( new THREE.TorusGeometry( 1, 0.4, 8, 20 ) ) );
check( 'torus normal', mesh( new THREE.TorusGeometry( 1, 0.4, 8, 20 ) ), { mode: 'normal' } );
check( 'torus input', mesh( new THREE.TorusGeometry( 1, 0.4, 8, 20 ) ), { mode: 'normal', useInputUVs: true } );
check( 'cylinder input', mesh( new THREE.CylinderGeometry( 1, 1, 6.4, 32, 1, true ) ), { mode: 'normal', useInputUVs: true } );
check( 'box input', mesh( new THREE.BoxGeometry() ), { useInputUVs: true } );
check( 'non-indexed', mesh( new THREE.BoxGeometry().toNonIndexed() ) );
check( 'overflow', group( mesh( new THREE.BoxGeometry() ), mesh( new THREE.BoxGeometry() ) ), { resolution: 16, padding: 7 } );
check( 'too dense', group( mesh( new THREE.BoxGeometry() ), mesh( new THREE.BoxGeometry() ) ), { texelsPerUnit: 100000 } );
check( 'nonmanifold', triangles( [ 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, - 1, 0, 0, 0, 1 ], [ 0, 1, 2, 1, 0, 3, 1, 0, 4, 0, 0, 0 ] ) );
check( 'empty', new THREE.Group() );
check( 'ignored shared vertices', triangles( [ 0, 0, 0, 1, 0, 0, 0, 1, 0, 0.5, 1e-8, 0 ], [ 0, 1, 2, 0, 1, 3 ] ) );
check( 'subtexel', group( mesh( new THREE.PlaneGeometry() ), triangles( [ 0, 0, 0, 1, 0, 0, 0.5, 2e-5, 0 ] ) ), { texelsPerUnit: 0.001 } );
check( 'split and repacked', mesh( new THREE.PlaneGeometry( 1, 1, 2, 2 ) ), { texelsPerUnit: 0.0000013182567385564074 } );
check( 'three planes', group( ...[ 0, 1, 2 ].map( () => mesh( new THREE.PlaneGeometry() ) ) ) );

{

	const stretched = new THREE.PlaneGeometry( 1, 1, 8, 8 );
	const uv = stretched.attributes.uv;
	for ( let i = 0; i < uv.count; i ++ ) uv.setX( i, uv.getX( i ) * 10 );
	check( 'reprojected input', mesh( stretched ), { useInputUVs: true } );

}

{

	// not one of three's: two materials meet inside a plane, and a morph target
	// and a bone bend it
	const geometry = new THREE.PlaneGeometry( 2, 2, 4, 4 );
	geometry.addGroup( 0, 48, 0 );
	geometry.addGroup( 48, Infinity, 1 );
	const position = geometry.attributes.position, morph = [];
	for ( let i = 0; i < position.count; i ++ ) morph.push( 0, 0, position.getX( i ) ** 2 );
	geometry.morphAttributes.position = [ new THREE.Float32BufferAttribute( morph, 3 ) ];
	geometry.morphTargetsRelative = true;
	const count = position.count, skinIndex = [], skinWeight = [];
	for ( let i = 0; i < count; i ++ ) {

		skinIndex.push( 0, 1, 0, 0 );
		skinWeight.push( 0.75, 0.25, 0, 0 );

	}

	geometry.setAttribute( 'skinIndex', new THREE.Uint16BufferAttribute( skinIndex, 4 ) );
	geometry.setAttribute( 'skinWeight', new THREE.Float32BufferAttribute( skinWeight, 4 ) );
	const skinned = new THREE.SkinnedMesh( geometry );
	const bones = [ new THREE.Bone(), new THREE.Bone() ];
	skinned.add( bones[ 0 ] );
	bones[ 0 ].add( bones[ 1 ] );
	skinned.bind( new THREE.Skeleton( bones ) );
	skinned.morphTargetInfluences = [ 0.5 ];
	bones[ 1 ].scale.set( 3, 1, 1 );
	check( 'posed', skinned );

}

console.log( JSON.stringify( cases ) );
