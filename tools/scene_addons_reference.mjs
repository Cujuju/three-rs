// Runs the scene addons of three.js' `examples/jsm/` (`utils/SceneUtils`,
// `utils/ColorUtils`, `utils/SceneOptimizer`, `misc/`, `objects/`,
// `environments/` and the vertex helpers) under node and prints what each one
// builds, as JSON. `tests/addons_scene.rs` builds the same scenes in the port
// and compares.
//
//   node tools/scene_addons_reference.mjs [three.js checkout]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. Each case's inputs are spelled out
// here and again in the Rust test; a change to one is a change to both.

import * as os from 'os';
import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const load = ( file ) => import( pathToFileURL( path.join( threeDir, file ) ).href );

const THREE = await load( 'build/three.module.js' );
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

const { mergeGroups } = await load( 'examples/jsm/utils/BufferGeometryUtils.js' );
const SceneUtils = await load( 'examples/jsm/utils/SceneUtils.js' );
const { setKelvin } = await load( 'examples/jsm/utils/ColorUtils.js' );
const { SceneOptimizer } = await load( 'examples/jsm/utils/SceneOptimizer.js' );
const { ShadowMesh } = await load( 'examples/jsm/objects/ShadowMesh.js' );
const { GroundedSkybox } = await load( 'examples/jsm/objects/GroundedSkybox.js' );
const { MarchingCubes } = await load( 'examples/jsm/objects/MarchingCubes.js' );
const { Gyroscope } = await load( 'examples/jsm/misc/Gyroscope.js' );
const RollerCoaster = await load( 'examples/jsm/misc/RollerCoaster.js' );
const { ColorEnvironment } = await load( 'examples/jsm/environments/ColorEnvironment.js' );
const { DebugEnvironment } = await load( 'examples/jsm/environments/DebugEnvironment.js' );
const { VertexNormalsHelper } = await load( 'examples/jsm/helpers/VertexNormalsHelper.js' );
const { VertexTangentsHelper } = await load( 'examples/jsm/helpers/VertexTangentsHelper.js' );

// Expected warnings go to stderr, away from the JSON.
console.warn = console.log = console.error;

const {
	BatchedMesh, Bone, BoxGeometry, BufferGeometry, CatmullRomCurve3, Color, Float32BufferAttribute, Group,
	InstancedBufferAttribute, InstancedMesh, Line, LineBasicMaterial, Matrix4, Mesh, MeshBasicMaterial,
	MeshStandardMaterial, Object3D, Plane, PlaneGeometry, Quaternion, Scene, Skeleton, SkinnedMesh,
	SphereGeometry, Texture, Uint16BufferAttribute, Vector3, Vector4,
} = THREE;

const array = ( attribute ) => Array.from( attribute.array );
const attributes = ( geometry ) => Object.fromEntries( Object.entries( geometry.attributes ).map( ( [ name, a ] ) => [ name, array( a ) ] ) );
const groups = ( geometry ) => geometry.groups.flatMap( ( g ) => [ g.start, g.count, g.materialIndex ] );

// Every node under `root`, parents first.
function tree( root ) {

	const nodes = [];
	root.traverse( ( o ) => nodes.push( {
		type: o.type,
		name: o.name,
		children: o.children.length,
		matrixWorld: o.matrixWorld.toArray(),
		color: o.material && ! Array.isArray( o.material ) ? o.material.color.getHex() : null,
	} ) );
	return nodes;

}

// The same generator as `random()` in the Rust test.
function seededRandom() {

	let seed = 1;
	return () => ( seed = ( seed * 16807 ) % 2147483647 ) / 2147483647;

}

// `Math.random` is the geometry's only source. Creating a geometry also draws
// from it, for the uuid, so those draws are returned for the port to skip.
function withRandom( build ) {

	const original = Math.random;
	let draws = 0;
	Math.random = () => draws ++;
	new BufferGeometry();
	const uuidDraws = draws;
	Math.random = seededRandom();
	const geometry = build();
	Math.random = original;
	return { uuidDraws, ...attributes( geometry ) };

}

const out = {};

{ // mergeGroups

	const indexed = new BoxGeometry( 1, 2, 3 );
	indexed.groups.forEach( ( group, i ) => group.materialIndex = [ 2, 0, 1, 0, 2, 0 ][ i ] );
	mergeGroups( indexed );

	const nonIndexed = new BufferGeometry();
	nonIndexed.setAttribute( 'position', new Float32BufferAttribute( new Array( 27 ).fill( 0 ), 3 ) );
	nonIndexed.addGroup( 0, 3, 1 );
	nonIndexed.addGroup( 6, 3, 0 );
	nonIndexed.addGroup( 3, 3, 1 );
	mergeGroups( nonIndexed );

	out.mergeGroups = [ indexed, nonIndexed ].map( ( g ) => ( { index: array( g.index ), groups: groups( g ) } ) );

}

{ // SceneUtils.createMeshesFromInstancedMesh

	const mesh = new InstancedMesh( new BoxGeometry(), new MeshBasicMaterial( { color: 0x336699 } ), 3 );
	mesh.name = 'instanced';
	mesh.position.set( 1, 2, 3 );
	mesh.rotation.set( 0.1, 0.2, 0.3 );
	for ( let i = 0; i < 3; i ++ ) {

		mesh.setMatrixAt( i, new Matrix4().compose(
			new Vector3( i, - i, 2 * i ),
			new Quaternion().setFromAxisAngle( new Vector3( 0, 1, 0 ), i ),
			new Vector3( 1, 1 + i, 2 )
		) );

	}

	const child = new Group();
	child.name = 'child';
	child.add( new Object3D() );
	mesh.add( child );
	out.fromInstanced = tree( SceneUtils.createMeshesFromInstancedMesh( mesh ) );

}

{ // SceneUtils.createMeshesFromMultiMaterialMesh

	const geometry = new BoxGeometry( 1, 2, 3 );
	geometry.groups.forEach( ( group, i ) => group.materialIndex = [ 2, 0, 1, 0, 2, 0 ][ i ] );
	const materials = [ 0xff0000, 0x00ff00, 0x0000ff ].map( ( color ) => new MeshBasicMaterial( { color } ) );
	const mesh = new Mesh( geometry, materials );
	mesh.name = 'multi';
	mesh.position.set( 1, 2, 3 );
	mesh.updateMatrixWorld();
	const object = SceneUtils.createMeshesFromMultiMaterialMesh( mesh );
	out.fromMultiMaterial = { tree: tree( object ), geometries: object.children.map( ( c ) => attributes( c.geometry ) ) };

	out.multiMaterialObject = tree( SceneUtils.createMultiMaterialObject( geometry, materials ) );

}

{ // SceneUtils.reduceVertices

	const scene = new Scene();
	scene.position.set( 0, 1, 0 );

	const morphed = new BoxGeometry( 1, 2, 3 );
	morphed.morphAttributes.position = [ new Float32BufferAttribute( array( morphed.attributes.position ).map( ( v, i ) => v + i * 0.1 ), 3 ) ];
	const mesh = new Mesh( morphed, new MeshBasicMaterial() );
	mesh.morphTargetInfluences[ 0 ] = 0.5;
	mesh.rotation.y = 0.7;
	scene.add( mesh );

	const line = new Line( new BufferGeometry().setFromPoints( [ new Vector3( 1, 2, 3 ), new Vector3( 4, 5, 6 ) ] ), new LineBasicMaterial() );
	line.scale.setScalar( 2 );
	mesh.add( line );

	const hidden = new Mesh( new BoxGeometry( 100, 100, 100 ), new MeshBasicMaterial() );
	hidden.visible = false;
	hidden.add( new Mesh( new BoxGeometry( 50, 50, 50 ), new MeshBasicMaterial() ) );
	scene.add( hidden );

	const skin = new BoxGeometry( 1, 1, 1 );
	const count = skin.attributes.position.count;
	skin.setAttribute( 'skinIndex', new Uint16BufferAttribute( Array.from( { length: count * 4 }, ( _, i ) => i % 4 === 1 ? 1 : 0 ), 4 ) );
	skin.setAttribute( 'skinWeight', new Float32BufferAttribute( Array.from( { length: count * 4 }, ( _, i ) => [ 0.25, 0.75, 0, 0 ][ i % 4 ] ), 4 ) );
	const bones = [ new Bone(), new Bone() ];
	bones[ 0 ].add( bones[ 1 ] );
	const skinned = new SkinnedMesh( skin, new MeshBasicMaterial() );
	skinned.add( bones[ 0 ] );
	skinned.bind( new Skeleton( bones ) );
	bones[ 1 ].position.set( 0, 2, 0 );
	bones[ 1 ].rotation.z = 0.5;
	skinned.position.x = 3;
	scene.add( skinned );

	// Rendering calls `updateMatrixWorld()`, which updates `bindMatrixInverse`
	// and so moves the skinned vertices.
	const vertices = () => SceneUtils.reduceVertices( scene, ( list, v ) => [ ...list, v.x, v.y, v.z ], [] );
	const beforeRendering = vertices();
	scene.updateMatrixWorld();
	out.reduceVertices = [ beforeRendering, vertices() ];

}

{ // SceneUtils.sortInstancedMesh

	const geometry = new BoxGeometry();
	geometry.setAttribute( 'weight', new InstancedBufferAttribute( new Float32Array( [ 0, 1, 2, 3, 4, 5, 6, 7 ] ), 2 ) );
	const mesh = new InstancedMesh( geometry, new MeshBasicMaterial(), 4 );
	const keys = [ 3, 1, 2, 1 ];
	keys.forEach( ( key, i ) => {

		mesh.setMatrixAt( i, new Matrix4().makeTranslation( key, i, 0 ) );
		mesh.setColorAt( i, new Color( key / 4, i / 4, 0 ) );

	} );
	SceneUtils.sortInstancedMesh( mesh, ( a, b ) => keys[ a ] - keys[ b ] );
	out.sortInstanced = { matrix: array( mesh.instanceMatrix ), color: array( mesh.instanceColor ), weight: array( geometry.attributes.weight ) };

}

{ // SceneUtils' generators

	const objects = {};
	for ( const [ name, parent ] of [ [ 'root' ], [ 'a', 'root' ], [ 'b', 'root' ], [ 'a1', 'a' ], [ 'a2', 'a' ], [ 'a11', 'a1' ], [ 'b1', 'b' ] ] ) {

		objects[ name ] = new Object3D();
		objects[ name ].name = name;
		if ( parent ) objects[ parent ].add( objects[ name ] );

	}

	objects.a1.visible = false;
	const names = ( generator ) => Array.from( generator, ( o ) => o.name );
	out.generators = {
		all: names( SceneUtils.traverseGenerator( objects.root ) ),
		visible: names( SceneUtils.traverseVisibleGenerator( objects.root ) ),
		ancestors: names( SceneUtils.traverseAncestorsGenerator( objects.a11 ) ),
	};

}

// ColorUtils.setKelvin
out.kelvin = [ 0, 1000, 1900, 1901, 2700, 5000, 6599, 6600, 6601, 10000, 40000, 50000 ].map( ( kelvin ) => [ kelvin, ...setKelvin( new Color(), kelvin ).toArray() ] );

{ // SceneOptimizer

	const scene = new Scene();
	const outer = new Group();
	outer.name = 'outer';
	outer.position.set( 1, 0, 0 );
	outer.rotation.y = 0.5;
	scene.add( outer );
	const inner = new Group();
	inner.name = 'inner';
	inner.scale.setScalar( 2 );
	outer.add( inner );
	const empty = new Group();
	empty.name = 'empty';
	empty.add( new Object3D() );
	scene.add( empty );

	const add = ( parent, name, geometry, parameters, position ) => {

		const mesh = new Mesh( geometry, parameters && new MeshStandardMaterial( parameters ) );
		mesh.name = name;
		mesh.position.fromArray( position );
		parent.add( mesh );

	};

	add( outer, 'red', new BoxGeometry( 1, 1, 1 ), { color: 0xff0000 }, [ 1, 0, 0 ] );
	add( inner, 'green', new BoxGeometry( 1, 1, 1 ), { color: 0x00ff00 }, [ 0, 1, 0 ] );
	add( inner, 'blue', new SphereGeometry( 1, 4, 3 ), { color: 0x0000ff }, [ 0, 0, 1 ] );
	add( scene, 'rough', new BoxGeometry( 1, 1, 1 ), { color: 0xffffff, roughness: 0.25 }, [ 5, 0, 0 ] );
	const map = new Texture();
	add( scene, 'mapped1', new BoxGeometry( 2, 1, 1 ), { map }, [ 0, 0, 1 ] );
	add( scene, 'mapped2', new BoxGeometry( 2, 1, 1 ), { map }, [ 0, 0, 2 ] );

	const displacementMap = new Texture();
	add( scene, 'relief1', new BoxGeometry(), { displacementMap }, [ 1, 0, 0 ] );
	add( scene, 'relief2', new BoxGeometry(), { displacementMap }, [ 2, 0, 0 ] );
	add( scene, 'otherRelief', new BoxGeometry(), { displacementMap: new Texture() }, [ 3, 0, 0 ] );

	add( scene, 'bare1', new BoxGeometry( 1, 1, 1 ), undefined, [ 1, 0, 0 ] );
	add( scene, 'bare2', new BoxGeometry( 1, 1, 1 ), undefined, [ 2, 0, 0 ] );

	new SceneOptimizer( scene ).toBatchedMesh();
	scene.updateMatrixWorld( true );

	const batches = [];
	scene.traverse( ( o ) => {

		if ( ! o.isBatchedMesh ) return;
		const instances = [];
		for ( let i = 0; i < o.instanceCount; i ++ ) {

			const range = o.getGeometryRangeAt( o.getGeometryIdAt( i ) );
			instances.push( {
				matrix: o.getMatrixAt( i, new Matrix4() ).toArray(),
				color: o.getColorAt( i, new Color() ).toArray().slice( 0, 3 ),
				range: [ range.vertexStart, range.vertexCount, range.indexStart, range.indexCount ],
			} );

		}

		batches.push( { instances, position: array( o.geometry.attributes.position ), index: array( o.geometry.index ) } );

	} );
	out.optimizer = { tree: tree( scene ), batches };

}

{ // ShadowMesh

	const mesh = new Mesh( new BoxGeometry(), new MeshBasicMaterial() );
	mesh.position.set( 1, 2, 3 );
	mesh.rotation.set( 0.1, 0.2, 0.3 );
	mesh.updateMatrixWorld();
	const shadow = new ShadowMesh( mesh );
	const plane = new Plane( new Vector3( 0.1, 1, 0.2 ).normalize(), 0.01 );
	out.shadowMesh = [ new Vector4( 5, 10, 2, 1 ), new Vector4( 5, 10, 2, 0.001 ) ].map( ( light ) => {

		shadow.update( plane, light );
		return shadow.matrix.toArray();

	} );

}

// GroundedSkybox
out.groundedSkybox = attributes( new GroundedSkybox( new Texture(), 15, 100, 8 ).geometry );

{ // Gyroscope

	const root = new Object3D();
	root.position.set( 1, 2, 3 );
	root.rotation.set( 0.4, 0.5, 0.6 );
	root.scale.set( 2, 3, 4 );
	const gyroscope = new Gyroscope();
	gyroscope.position.set( 4, 5, 6 );
	gyroscope.rotation.x = 0.3;
	root.add( gyroscope );
	const child = new Object3D();
	child.position.set( 7, 8, 9 );
	gyroscope.add( child );
	root.updateMatrixWorld();
	const first = tree( root );
	root.rotation.y = 2;
	root.updateMatrixWorld();
	const orphan = new Gyroscope();
	orphan.position.x = 5;
	orphan.updateMatrixWorld();
	out.gyroscope = [ first, tree( root ), tree( orphan ) ];

}

// The environments
out.environments = [ new ColorEnvironment( 0x336699 ), new DebugEnvironment() ].map( ( scene ) => {

	scene.updateMatrixWorld();
	return {
		tree: tree( scene ),
		meshes: scene.children.filter( ( o ) => o.isMesh ).map( ( { geometry, material } ) => ( {
			type: material.type,
			side: material.side,
			emissive: material.emissive ? material.emissive.getHex() : 0,
			emissiveIntensity: material.emissive ? material.emissiveIntensity : 1,
			roughness: material.roughness ?? 1,
			metalness: material.metalness ?? 0,
			attributes: attributes( geometry ),
		} ) ),
		lights: scene.children.filter( ( o ) => o.isLight ).map( ( l ) => [ l.color.getHex(), l.intensity, l.distance, l.decay ] ),
	};

} );

{ // VertexNormalsHelper and VertexTangentsHelper

	const geometry = new SphereGeometry( 1, 5, 4 );
	const count = geometry.attributes.position.count;
	geometry.setAttribute( 'tangent', new Float32BufferAttribute( Array.from( { length: count * 4 }, ( _, i ) => [ 0.6, 0, 0.8, 1 ][ i % 4 ] ), 4 ) );
	const mesh = new Mesh( geometry, new MeshBasicMaterial() );
	mesh.position.set( 1, 2, 3 );
	mesh.scale.set( 1, 2, 3 );
	const helpers = [ new VertexNormalsHelper( mesh, 0.5 ), new VertexTangentsHelper( mesh, 0.25 ) ];
	const positions = () => helpers.map( ( helper ) => array( helper.geometry.attributes.position ) );
	const first = positions();
	mesh.rotation.z = 1;
	helpers.forEach( ( helper ) => helper.update() );
	out.vertexHelpers = [ first, positions() ];

}

{ // RollerCoaster

	const curve = new CatmullRomCurve3( [ [ 20, 4, 0 ], [ 10, 18, 15 ], [ - 15, 6, 12 ], [ - 18, 12, - 10 ], [ 5, 3, - 20 ] ].map( ( p ) => new Vector3( ...p ) ), true );
	const landscape = new Mesh( new PlaneGeometry( 300, 300, 4, 4 ).rotateX( - Math.PI / 2 ).translate( 0, 1, 0 ), new MeshBasicMaterial() );
	landscape.rotation.z = 0.1;
	landscape.updateMatrixWorld();
	out.rollerCoaster = {
		track: attributes( new RollerCoaster.RollerCoasterGeometry( curve, 30 ) ),
		lifters: attributes( new RollerCoaster.RollerCoasterLiftersGeometry( curve, 20 ) ),
		shadow: attributes( new RollerCoaster.RollerCoasterShadowGeometry( curve, 30 ) ),
		sky: withRandom( () => new RollerCoaster.SkyGeometry() ),
		trees: withRandom( () => new RollerCoaster.TreesGeometry( landscape ) ),
	};

}

{ // MarchingCubes

	const snapshot = ( cubes ) => ( {
		field: Array.from( cubes.field ),
		palette: Array.from( cubes.palette ),
		count: cubes.count,
		drawRange: [ cubes.geometry.drawRange.start, cubes.geometry.drawRange.count ],
		attributes: attributes( cubes.geometry ),
	} );
	const cubes = new MarchingCubes( 14, new MeshBasicMaterial( { vertexColors: true } ), true, true, 1000 );
	cubes.addBall( 0.5, 0.55, 0.45, 1.2, 12 );
	cubes.addBall( 0.3, 0.4, 0.6, 0.6, 12, new Color( 1, 0, 0.5 ) );
	cubes.addBall( 0.6, 0.6, 0.5, - 0.2, 12 );
	cubes.addPlaneX( 2, 12 );
	cubes.addPlaneY( 2, 12 );
	cubes.addPlaneZ( 1, 12 );
	cubes.setCell( 5, 6, 7, 500 );
	cubes.update();
	const first = snapshot( cubes );

	cubes.reset();
	cubes.isolation = 40;
	cubes.addBall( 0.5, 0.5, 0.5, 1, 10 );
	cubes.blur( 0.5 );
	cubes.update();
	const second = snapshot( cubes );

	const flat = new MarchingCubes( 14, new MeshBasicMaterial(), false, false, 20 );
	flat.material.flatShading = true;
	flat.addBall( 0.5, 0.5, 0.5, 1.2, 12 );
	flat.update();

	out.marchingCubes = [ first, second, snapshot( flat ) ];

}

process.stdout.write( JSON.stringify( out ) );
