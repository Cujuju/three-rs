// Runs three.js' SceneUtils, SceneOptimizer, ColorUtils and
// GeometryCompressionUtils for `tests/addons_scene_utils.rs`, which repeats
// each case in the same order.
//
//   node tools/addons_scene_utils_reference.mjs <three.js checkout>
import { THREE, load, attribute, geometry, randomSource, randomVector, times, print } from './addons_reference_lib.mjs';

const {
	Bone, BoxGeometry, BufferAttribute, BufferGeometry, Color, Group,
	InstancedBufferAttribute, InstancedInterleavedBuffer, InstancedMesh,
	InterleavedBufferAttribute, Matrix4, Mesh, MeshBasicMaterial,
	MeshStandardMaterial, Points, Scene, Skeleton, SkinnedMesh, SphereGeometry
} = THREE;
const SceneUtils = await load( 'examples/jsm/utils/SceneUtils.js' );
const { SceneOptimizer } = await load( 'examples/jsm/utils/SceneOptimizer.js' );
const { setKelvin } = await load( 'examples/jsm/utils/ColorUtils.js' );
const Compression = await load( 'examples/jsm/utils/GeometryCompressionUtils.js' );

const COUNT = 5;

// Instances whose every per-instance value is told apart.
function instanced() {

	const geometry = new BoxGeometry();
	geometry.setAttribute( 'plain', new InstancedBufferAttribute( new Float32Array( times( COUNT * 2, i => i ) ), 2 ) );
	geometry.setAttribute( 'packed', new InstancedBufferAttribute( new Uint8Array( times( COUNT * 4, i => i * 10 ) ), 4, true ) );
	const shared = new InstancedInterleavedBuffer( new Float32Array( times( COUNT * 5, i => 100 + i ) ), 5 );
	geometry.setAttribute( 'first', new InterleavedBufferAttribute( shared, 3, 0 ) );
	geometry.setAttribute( 'second', new InterleavedBufferAttribute( shared, 1, 4 ) );

	const mesh = new InstancedMesh( geometry, new MeshBasicMaterial(), COUNT );
	mesh.name = 'instances';
	mesh.position.set( 1, 2, 3 );
	mesh.rotation.set( 0.5, 0, 0 );
	const random = randomSource( 7 );
	for ( let i = 0; i < COUNT; i ++ ) {

		mesh.setMatrixAt( i, new Matrix4().makeTranslation( randomVector( random, 10 ) ) );
		mesh.setColorAt( i, new Color( random(), random(), random() ) );
		mesh.setMorphAt( i, { morphTargetInfluences: [ random(), random() ] } );

	}

	return mesh;

}

function sorted() {

	const mesh = instanced();
	const x = times( COUNT, i => mesh.instanceMatrix.array[ i * 16 + 12 ] );
	SceneUtils.sortInstancedMesh( mesh, ( a, b ) => x[ a ] - x[ b ] );
	const { plain, packed, first } = mesh.geometry.attributes;
	return {
		matrices: Array.from( mesh.instanceMatrix.array ),
		colors: Array.from( mesh.instanceColor.array ),
		// three.js' row holds the base influence too.
		morphs: times( COUNT, i => Array.from( mesh.morphTexture.image.data.slice( i * 3 + 1, i * 3 + 3 ) ) ),
		plain: Array.from( plain.array ),
		packed: Array.from( packed.array ),
		shared: Array.from( first.data.array )
	};

}

const worlds = group => {

	group.updateMatrixWorld( true );
	return group.children.map( child => child.matrixWorld.toArray() );

};

function multiMaterial() {

	const source = new BoxGeometry( 1, 2, 3 );
	source.setAttribute( 'color', new BufferAttribute( new Uint8Array( times( 72, i => i * 3 ) ), 3, true ) );
	const materials = times( 3, i => new MeshBasicMaterial( { opacity: i / 4 } ) );
	source.groups.forEach( ( group, i ) => group.materialIndex = i % 3 );
	const mesh = new Mesh( source, materials );
	mesh.position.set( 4, 5, 6 );
	const group = SceneUtils.createMeshesFromMultiMaterialMesh( mesh );
	return {
		worlds: worlds( group ),
		geometries: group.children.map( child => geometry( child.geometry ) ),
		opacities: group.children.map( child => child.material.opacity )
	};

}

// A morphed mesh, points, a skinned mesh and a hidden mesh under a moved root.
function reduced() {

	const root = new Group();
	root.position.set( 3, 0, 0 );
	root.scale.setScalar( 2 );

	const morphed = new BoxGeometry();
	morphed.morphAttributes.position = [ new BufferAttribute( new Float32Array( times( 72, i => i / 10 ) ), 3 ) ];
	const mesh = new Mesh( morphed, new MeshBasicMaterial() );
	mesh.morphTargetInfluences[ 0 ] = 0.5;
	mesh.rotation.set( 0.25, 0, 0 );
	root.add( mesh );

	const points = new Points( new BoxGeometry(), new MeshBasicMaterial() );
	points.position.set( 0, 7, 0 );
	root.add( points );

	const skin = new BoxGeometry();
	skin.setAttribute( 'skinIndex', new BufferAttribute( new Uint16Array( 24 * 4 ), 4 ) );
	skin.setAttribute( 'skinWeight', new BufferAttribute( new Float32Array( times( 24 * 4, i => i % 4 === 0 ? 1 : 0 ) ), 4 ) );
	const skinned = new SkinnedMesh( skin, new MeshBasicMaterial() );
	const bone = new Bone();
	skinned.add( bone );
	skinned.position.set( 0, 0, 9 );
	root.add( skinned );
	root.updateMatrixWorld( true );
	skinned.bind( new Skeleton( [ bone ] ) );
	bone.position.set( 0, 1, 0 );

	const hidden = new Mesh( new BoxGeometry(), new MeshBasicMaterial() );
	hidden.visible = false;
	root.add( hidden );

	return SceneUtils.reduceVertices( root, ( vertices, v ) => [ ...vertices, v.toArray() ], [] );

}

function optimized() {

	const scene = new Scene();
	const red = () => new MeshStandardMaterial( { color: 0xff0000, roughness: 0.5 } );
	const blue = () => new MeshStandardMaterial( { color: 0x0000ff, roughness: 0.5 } );
	const other = new MeshStandardMaterial( { roughness: 0.25 } );
	const moved = new Group();
	moved.position.set( 1, 2, 3 );
	scene.add( moved );
	const emptied = new Group();
	scene.add( emptied );
	const add = ( parent, geometry, material, x ) => {

		const mesh = new Mesh( geometry, material );
		mesh.name = `mesh${ x }`;
		mesh.position.x = x;
		parent.add( mesh );

	};

	add( moved, new BoxGeometry(), red(), 1 );
	add( emptied, new BoxGeometry(), blue(), 2 );
	add( emptied, new SphereGeometry( 1, 8, 4 ), blue(), 3 );
	add( scene, new BoxGeometry(), other, 4 );
	new SceneOptimizer( scene ).toBatchedMesh();

	const tree = object => [ object.name, object.type, object.children.map( tree ) ];
	const batch = moved.children[ 0 ];
	const matrix = new Matrix4();
	return {
		tree: tree( scene ),
		instances: batch.instanceCount,
		vertices: batch.geometry.attributes.position.count,
		indices: batch.geometry.index.count,
		matrices: times( batch.instanceCount, i => batch.getMatrixAt( i, matrix ).toArray() ),
		color: batch.material.color.toArray()
	};

}

function compressed() {

	const results = {};
	const normals = () => {

		const random = randomSource( 11 );
		const values = times( 200, () => randomVector( random, 2 ).normalize().toArray() ).flat();
		// The axes, where the encodings' branches meet.
		values.push( 1, 0, 0, - 1, 0, 0, 0, 1, 0, 0, - 1, 0, 0, 0, 1, 0, 0, - 1 );
		return new BufferGeometry().setAttribute( 'normal', new BufferAttribute( new Float32Array( values ), 3 ) );

	};

	for ( const method of [ 'DEFAULT', 'OCT1Byte', 'OCT2Byte', 'ANGLES' ] ) {

		const geometry = normals();
		Compression.compressNormals( geometry, method );
		Compression.compressNormals( geometry, 'DEFAULT' ); // packed already
		results[ method ] = attribute( geometry.attributes.normal );

	}

	const sphere = new SphereGeometry( 2, 12, 8 );
	Compression.compressPositions( sphere );
	Compression.compressUvs( sphere );
	results.position = attribute( sphere.attributes.position );
	results.uv = attribute( sphere.attributes.uv );
	results.radius = sphere.boundingSphere.radius;
	const flat = new BoxGeometry( 1, 0, 1 );
	flat.attributes.uv.array.forEach( ( v, i, array ) => array[ i ] = v * 3 - 0.5 );
	Compression.compressPositions( flat );
	Compression.compressUvs( flat );
	results.flatPosition = attribute( flat.attributes.position );
	results.wideUv = attribute( flat.attributes.uv );
	return results;

}

print( {
	sorted: sorted(),
	expanded: worlds( SceneUtils.createMeshesFromInstancedMesh( instanced() ) ),
	multiMaterial: multiMaterial(),
	reduced: reduced(),
	optimized: optimized(),
	kelvin: [ 500, 1000, 1900, 3200, 6500, 6600, 6700, 10000, 50000 ].map( k => setKelvin( new Color(), k ).toArray() ),
	compressed: compressed()
} );
