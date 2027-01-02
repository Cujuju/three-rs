// Runs three.js' `examples/jsm/utils/BufferGeometryUtils.js` for
// `tests/addons_buffer_geometry_utils.rs`, which repeats each case in the same
// order.
//
//   node tools/addons_buffer_geometry_utils_reference.mjs <three.js checkout>
import {
	THREE, load, errorOf, attribute, geometry, randomSource, randomVector, times, print
} from './addons_reference_lib.mjs';

const {
	Bone, BoxGeometry, BufferAttribute, BufferGeometry, Float32BufferAttribute, Matrix4, Mesh, PlaneGeometry,
	Skeleton, SkinnedMesh, SphereGeometry, TorusKnotGeometry
} = THREE;
const utils = await load( 'examples/jsm/utils/BufferGeometryUtils.js' );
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

const sphere = () => new SphereGeometry( 1, 8, 6 );

// a box whose attributes share one interleaved buffer
function interleavedBox() {

	const g = box();
	const names = [ 'position', 'normal', 'uv' ];
	const views = utils.interleaveAttributes( names.map( name => g.attributes[ name ] ) );
	names.forEach( ( name, i ) => g.setAttribute( name, views[ i ] ) );
	return g;

}

function merged() {

	const relative = box();
	relative.morphTargetsRelative = true;
	relative.morphAttributes.position = [ relative.attributes.position.clone() ];
	return [
		[ [ box(), knot(), sphere() ], true ],
		[ [ box().toNonIndexed(), sphere().toNonIndexed() ], true ],
		[ [ interleavedBox(), box() ] ],
		[ [ typedPlane(), typedPlane() ] ],
		[ [ only( box(), [ 'position' ] ) ] ],
		[ [ relative, relative ] ],
	].map( args => geometry( utils.mergeGeometries( ...args ) ) );

}

function mergeFailures() {

	const relative = box();
	relative.morphTargetsRelative = true;
	const morphing = box();
	morphing.morphAttributes.position = [ box().attributes.position ];
	const { count } = box().attributes.position;
	const withNormal = ( ...args ) => box().setAttribute( 'normal', new BufferAttribute( ...args ) );
	return [
		[ box(), box().toNonIndexed() ],
		[ only( box(), [ 'position' ] ), box() ],
		[ box(), only( box(), [ 'position' ] ) ],
		[ box(), relative ],
		[ box(), morphing ],
		[ morphing, box() ],
		[ new BufferGeometry(), new BufferGeometry(), true ],
		[ box(), withNormal( new Uint8Array( count * 3 ), 3 ) ],
		[ box(), withNormal( new Float32Array( count * 4 ), 4 ) ],
		[ box(), withNormal( new Float32Array( count * 3 ), 3, true ) ],
	].map( ( [ a, b, groups ] ) => errorOf( () => utils.mergeGeometries( [ a, b ], groups ) ) );

}

const grouped = () => [ box(), box().toNonIndexed() ].map( g => {

	[ 2, 0, 1, 0, 2, 1 ].forEach( ( material, i ) => g.groups[ i ].materialIndex = material );
	return geometry( utils.mergeGroups( g ) );

} );

const tangents = () => [ [ typedPlane(), true ], [ box(), true ], [ knot(), false ], [ knot(), true ], [ new SphereGeometry( 1, 8, 6 ), true ], [ terrain( 6, [ 'normal', 'uv' ] ), true ] ]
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

const creased = () => [ [ box() ], [ knot(), 0.3 ], [ sphere(), 0.9 ], [ terrain( 6 ), 0.4 ], [ terrain( 6 ), 0.4, 0.5 ] ]
	.map( args => geometry( utils.toCreasedNormals( ...args ) ) );

print( {
	merged: merged(), mergeFailures: mergeFailures(), grouped: grouped(), tangents: tangents(),
	interleaved: interleaved(), drawModes: drawModes(), morphed: morphed(), creased: creased(),
} );
