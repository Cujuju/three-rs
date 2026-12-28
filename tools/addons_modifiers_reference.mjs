// Runs three.js' `examples/jsm/modifiers`, `GeometryCompressionUtils` and
// `BufferGeometryUtils` for `tests/addons_modifiers.rs`, which repeats each
// case in the same order. SimplifyModifier runs the vendored meshoptimizer.
import {
	THREE, load, errorOf, attribute, geometry, randomSource, randomVector, times, print
} from './addons_reference_lib.mjs';

const {
	Bone, BoxGeometry, BufferAttribute, BufferGeometry, Float32BufferAttribute, Matrix4, Mesh, PlaneGeometry,
	Skeleton, SkinnedMesh, SphereGeometry, TorusKnotGeometry
} = THREE;
const utils = await load( 'examples/jsm/utils/BufferGeometryUtils.js' );
const compression = await load( 'examples/jsm/utils/GeometryCompressionUtils.js' );
const { EdgeSplitModifier } = await load( 'examples/jsm/modifiers/EdgeSplitModifier.js' );
const { SimplifyModifier } = await load( 'examples/jsm/modifiers/SimplifyModifier.js' );
const { TessellateModifier } = await load( 'examples/jsm/modifiers/TessellateModifier.js' );
const MikkTSpace = await load( 'examples/jsm/libs/mikktspace.module.js' );
await MikkTSpace.ready;

const box = () => new BoxGeometry( 1, 2, 3, 2, 2, 2 );
const knot = () => new TorusKnotGeometry( 1, 0.4, 48, 8 );

// a plane with random heights, without attributes that would keep seams
function terrain( segments, keep = [] ) {

	const random = randomSource( 21 );
	const plane = new PlaneGeometry( 4, 4, segments, segments );
	const position = plane.attributes.position;
	for ( let i = 0; i < position.count; i ++ ) position.setZ( i, random() * 0.5 );
	for ( const name of [ 'normal', 'uv' ] ) if ( ! keep.includes( name ) ) plane.deleteAttribute( name );
	return plane;

}

function only( source, names ) {

	for ( const name of Object.keys( source.attributes ) ) if ( ! names.includes( name ) ) source.deleteAttribute( name );
	return source;

}

function typedPlane() {

	const plane = new PlaneGeometry();
	plane.setAttribute( 'normal', new BufferAttribute( new Int8Array( [ 0, 0, 127, 0, 0, 127, 0, 0, 127, 0, 0, 127 ] ), 3, true ) );
	plane.setAttribute( 'color', new BufferAttribute( new Uint8Array( [ 255, 128, 0, 255, 128, 0, 255, 128, 0, 255, 128, 0 ] ), 3, true ) );
	return plane;

}

const shortPlane = () => new PlaneGeometry().setAttribute( 'opacity', new THREE.InstancedBufferAttribute( new Float32Array( [ 0.75 ] ), 1 ) );

const edgeSplit = () => {

	const modifier = new EdgeSplitModifier();
	const cases = [ [ typedPlane(), 0.5, true ], [ box(), 0.5, true ], [ box(), 2, false ], [ knot(), 0.4, true ], [ knot(), 0.4, false ],
		[ only( box().toNonIndexed(), [ 'position' ] ), 1, true ], [ new SphereGeometry( 1, 8, 6 ).toNonIndexed(), 0.7, true ] ];
	return cases.map( args => geometry( modifier.modify( ...args ) ) );

};

async function simplify() {

	const modifier = new SimplifyModifier();
	const cases = [
		// indexed
		[ terrain( 12 ), 100 ], [ terrain( 12, [ 'normal' ] ), 80 ], [ terrain( 12, [ 'uv' ] ), 80 ],
		[ terrain( 20, [ 'normal', 'uv' ] ), 300 ],
		[ box(), 20 ], [ only( box(), [ 'position' ] ), 30 ],
		[ knot(), 200 ], [ knot(), 420 ], [ only( knot(), [ 'position' ] ), 300 ], [ only( knot(), [ 'position', 'uv' ] ), 250 ],
		[ new SphereGeometry( 1, 24, 16 ), 200 ], [ only( new SphereGeometry( 1, 24, 16 ), [ 'position', 'normal' ] ), 300 ],
		// welded
		[ knot().toNonIndexed(), 200 ], [ only( knot().toNonIndexed(), [ 'position' ] ), 250 ],
		[ only( new SphereGeometry( 1, 24, 16 ).toNonIndexed(), [ 'position', 'normal' ] ), 150 ],
		// nothing to remove, and more than there is
		[ shortPlane(), 0 ], [ box(), 0 ], [ knot(), 100000 ],
	];
	const result = [];
	for ( const args of cases ) result.push( geometry( await modifier.modify( ...args ) ) );
	return result;

}

function tessellate() {

	const colored = box();
	const random = randomSource( 22 );
	const { count } = colored.attributes.position;
	colored.setAttribute( 'color', new BufferAttribute( Float32Array.from( { length: count * 3 }, random ), 3 ) );
	colored.setAttribute( 'uv1', new BufferAttribute( Float32Array.from( { length: count * 2 }, random ), 2 ) );
	return [
		new TessellateModifier( 1, 1 ).modify( typedPlane() ),
		new TessellateModifier().modify( box() ),
		new TessellateModifier( 0.5, 4 ).modify( colored ),
		new TessellateModifier( 0.3, 2 ).modify( only( knot(), [ 'position' ] ) ),
	].map( geometry );

}

function compress() {

	const normals = [ 'DEFAULT', 'OCT1Byte', 'OCT2Byte', 'ANGLES' ].map( method => {

		const g = new SphereGeometry( 1, 16, 12 );
		compression.compressNormals( g, method );
		return geometry( g );

	} );
	const typed = typedPlane();
	compression.compressNormals( typed, 'OCT1Byte' );
	compression.compressNormals( typed, 'DEFAULT' );
	const positions = knot();
	compression.compressPositions( positions );
	const { center, radius } = positions.boundingSphere;
	const uvs = [ 1, 3 ].map( scale => {

		const g = box();
		for ( let i = 0; i < g.attributes.uv.array.length; i ++ ) g.attributes.uv.array[ i ] *= scale;
		compression.compressUvs( g );
		return geometry( g );

	} );
	return { normals, typed: geometry( typed ), box: [ positions.boundingBox.min.toArray(), positions.boundingBox.max.toArray() ], positions: geometry( positions ), sphere: [ ...center.toArray(), radius ], uvs };

}

const tangents = () => [ [ shortPlane(), true ], [ box(), true ], [ knot(), false ], [ knot(), true ], [ new SphereGeometry( 1, 8, 6 ), true ], [ terrain( 6, [ 'normal', 'uv' ] ), true ] ]
	.map( ( [ g, negate ] ) => geometry( utils.computeMikkTSpaceTangents( g, MikkTSpace, negate ) ) );

function interleaved() {

	const { position, normal, uv } = box().attributes;
	const views = utils.interleaveAttributes( [ position, normal, uv ] );
	const g = new BufferGeometry();
	views.forEach( ( view, i ) => g.setAttribute( [ 'position', 'normal', 'uv' ][ i ], view ) );
	const bytes = utils.estimateBytesUsed( g );
	const mixed = errorOf( () => utils.interleaveAttributes( [ position, new BufferAttribute( new Uint8Array( 72 ), 3 ) ] ) );
	const buffer = Array.from( views[ 0 ].data.array );
	const layout = views.map( v => [ v.data.stride, v.offset, v.itemSize ] );
	const clone = attribute( utils.deepCloneAttribute( views[ 1 ] ) );
	utils.deinterleaveGeometry( g );
	return { buffer, layout, bytes, boxBytes: utils.estimateBytesUsed( box() ), mixed, clone, plain: geometry( g ) };

}

function drawModes() {

	const strip = () => {

		const random = randomSource( 23 );
		const g = new BufferGeometry().setFromPoints( times( 9, () => randomVector( random, 2 ) ) );
		g.addGroup( 0, 6, 0 );
		return g;

	};
	const indexed = strip().setIndex( [ 0, 2, 4, 6, 8, 1, 3 ] );
	return [
		utils.toTrianglesDrawMode( strip(), THREE.TriangleStripDrawMode ),
		utils.toTrianglesDrawMode( strip(), THREE.TriangleFanDrawMode ),
		utils.toTrianglesDrawMode( indexed.clone(), THREE.TriangleStripDrawMode ),
		utils.toTrianglesDrawMode( indexed.clone(), THREE.TriangleFanDrawMode ),
	].map( geometry );

}

function morphed() {

	const random = randomSource( 24 );
	const targets = count => [ 0, 1 ].map( () => new Float32BufferAttribute( times( count * 3, () => random() - 0.5 ), 3 ) );
	const morphing = relative => {

		const g = box();
		const { count } = g.attributes.position;
		g.morphAttributes = { position: targets( count ), normal: targets( count ) };
		g.morphTargetsRelative = relative;
		return g;

	};
	const results = [ [ true, box().toNonIndexed() ], [ true, morphing( true ) ], [ false, morphing( false ) ] ].map( ( [ , g ] ) => {

		const mesh = new Mesh( g );
		if ( mesh.morphTargetInfluences ) mesh.morphTargetInfluences.splice( 0, 2, 0.75, - 0.5 );
		return mesh;

	} );

	const part = new Mesh( morphing( true ), [ results[ 0 ].material, results[ 0 ].material ] );
	part.morphTargetInfluences.splice( 0, 2, 0, 1 );
	part.geometry.setDrawRange( 6, 60 );
	results.push( part );

	const skinned = box();
	const { count } = skinned.attributes.position;
	skinned.setAttribute( 'skinIndex', new BufferAttribute( Uint16Array.from( { length: count * 4 }, ( _, i ) => i % 2 ), 4 ) );
	skinned.setAttribute( 'skinWeight', new Float32BufferAttribute( times( count * 4, i => [ 0.5, 0.25, 0.25, 0 ][ i % 4 ] ), 4 ) );
	const skin = new SkinnedMesh( skinned );
	const bones = [ new Bone(), new Bone() ];
	bones[ 0 ].add( bones[ 1 ] );
	skin.add( bones[ 0 ] );
	skin.bind( new Skeleton( bones, [ new Matrix4(), new Matrix4() ] ), new Matrix4() );
	bones[ 0 ].position.set( 0, 1, 0 );
	bones[ 1 ].rotation.set( 0, 0, 0.5 );
	skin.updateMatrixWorld( true );
	results.push( skin );

	return results.map( mesh => {

		const { morphedPositionAttribute, morphedNormalAttribute } = utils.computeMorphedAttributes( mesh );
		return [ attribute( morphedPositionAttribute ), attribute( morphedNormalAttribute ) ];

	} );

}

const creased = () => [ [ box() ], [ knot(), 0.3 ], [ new SphereGeometry( 1, 8, 6 ), 0.9 ], [ only( terrain( 6 ), [ 'position' ] ), 0.4 ] ]
	.map( args => geometry( utils.toCreasedNormals( ...args ) ) );

print( {
	edgeSplit: edgeSplit(), simplify: await simplify(), tessellate: tessellate(), compress: compress(),
	tangents: tangents(), interleaved: interleaved(), drawModes: drawModes(), morphed: morphed(), creased: creased(),
} );
