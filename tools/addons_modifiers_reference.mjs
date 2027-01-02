// Runs three.js' `examples/jsm/modifiers` for `tests/addons_modifiers.rs`,
// which repeats each case in the same order. SimplifyModifier runs the
// vendored meshoptimizer.
//
//   node tools/addons_modifiers_reference.mjs <three.js checkout>
import { THREE, load, geometry, randomSource, print } from './addons_reference_lib.mjs';

const { BoxGeometry, BufferAttribute, PlaneGeometry, SphereGeometry, TorusKnotGeometry } = THREE;
const { EdgeSplitModifier } = await load( 'examples/jsm/modifiers/EdgeSplitModifier.js' );
const { SimplifyModifier } = await load( 'examples/jsm/modifiers/SimplifyModifier.js' );
const { TessellateModifier } = await load( 'examples/jsm/modifiers/TessellateModifier.js' );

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
		[ typedPlane(), 0 ], [ box(), 0 ], [ knot(), 100000 ],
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

print( { edgeSplit: edgeSplit(), simplify: await simplify(), tessellate: tessellate() } );
