// Run the CPU side of three.js' SeamStitchGenerator and LightMapper on small
// scenes and print what they find, for tests/addons_baking_seams.rs, which
// builds the same scenes:
//
//   node tools/baking_reference.mjs <three.js checkout> > tests/fixtures/baking_reference.json
//
// findSeams(), createSystem() and computeCharts() are not exported, so their
// source is cut out of the add-ons as it is and evaluated with three's build.
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const root = path.resolve( process.argv[ 2 ] );
const load = file => import( pathToFileURL( path.join( root, file ) ) );
const THREE = await load( 'build/three.module.js' );
const { unwrapUVs } = await load( 'examples/jsm/utils/unwrapUVs.js' );

// the top-level function of a name, up to the brace that closes it

function cut( file, names, prelude = '' ) {

	const source = fs.readFileSync( path.join( root, file ), 'utf8' );
	const functions = names.map( name => {

		const start = source.indexOf( `\nfunction ${ name }(` );
		const end = source.indexOf( '\n}\n', start );
		if ( start < 0 || end < 0 ) throw new Error( `${ file } has no ${ name }()` );
		return source.slice( start, end + 3 );

	} );
	const constants = source.match( /^const [A-Z_]+ = [^;]+;$/gm ).join( '\n' );
	return new Function( 'THREE', `const { Box3, Matrix3, Vector2, Vector3 } = THREE; ${ prelude }
		${ constants }
		${ functions.join( '\n' ) }
		return { ${ names.join( ', ' ) }, NORMAL_THRESHOLD: typeof NORMAL_THRESHOLD === 'undefined' ? 0 : NORMAL_THRESHOLD, SAMPLES_PER_TEXEL: typeof SAMPLES_PER_TEXEL === 'undefined' ? 0 : SAMPLES_PER_TEXEL };` )( THREE );

}

const seam = cut( 'examples/jsm/utils/SeamStitchGenerator.js', [ 'uvName', 'collectMeshes', 'findSeams', 'createSystem' ],
	'const _a = new Vector3(), _b = new Vector3(), _normalMatrix = new Matrix3(), _box = new Box3();' );
const { computeCharts } = cut( 'examples/jsm/lighting/LightMapper.js', [ 'computeCharts' ] );

// an array as its length, the FNV-1a hash of its 32-bit words, and the first of them

function digest( array ) {

	const words = new Uint32Array( array.buffer, array.byteOffset, array.length );
	let hash = 0xcbf29ce484222325n;
	for ( const word of words ) hash = ( ( hash ^ BigInt( word ) ) * 0x100000001b3n ) & 0xffffffffffffffffn;
	return { length: words.length, hash: hash.toString( 16 ), first: Array.from( words.subarray( 0, 24 ) ) };

}

const mesh = geometry => new THREE.Mesh( geometry );
const cases = [];

function check( name, object, sizes, channel = 1 ) {

	const seams = seam.findSeams( seam.collectMeshes( object, channel ), seam.NORMAL_THRESHOLD, channel );
	const systems = sizes.map( ( [ width, height ] ) => {

		const { texels, ranges, entries, corners, fractions, weights } = seam.createSystem( seams, width, height, seam.SAMPLES_PER_TEXEL );
		return { width, height, texels: digest( texels ), ranges: digest( ranges ), entries: digest( entries ), corners: digest( corners ), fractions: digest( fractions ), weights: digest( weights ) };

	} );
	const charts = [];
	object.traverse( child => {

		if ( child.isMesh !== true || child.geometry.getAttribute( 'uv1' ) === undefined ) return;
		const { array, count } = computeCharts( child.geometry );
		charts.push( { count, array: digest( array ) } );

	} );
	cases.push( { name, seams: digest( seams ), systems, charts } );

}

// webgpu_baking_lightmap's Cornell box

{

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
	unwrapUVs( room, { resolution: 1024, padding: 3 } );
	check( 'cornell box', room, [ [ 1024, 1024 ], [ 200, 200 ], [ 256, 128 ] ] );

}

// a torus and a sphere under a turned and unevenly scaled parent, so that the
// normals need the normal matrix

{

	const nested = new THREE.Group();
	nested.rotation.set( 0.5, 0.3, 0.2 );
	nested.scale.set( 2, 0.7, 1.3 );
	const torus = mesh( new THREE.TorusGeometry( 1, 0.4, 8, 20 ) );
	const ball = mesh( new THREE.SphereGeometry( 1, 16, 8 ) );
	ball.position.set( 3, 0, 0 );
	ball.scale.set( - 1, 1, 2 );
	nested.add( torus, ball );
	unwrapUVs( nested, { resolution: 256, padding: 2 } );
	check( 'nested', nested, [ [ 256, 256 ] ] );

}

// the sphere's own uv: its seam is at the border of the map, where half of the
// texels are outside

check( 'own uv', mesh( new THREE.SphereGeometry( 1, 32, 16 ) ), [ [ 64, 32 ] ], 0 );

// without an index and without normals, where every edge of the box is a seam

{

	const box = mesh( new THREE.BoxGeometry().toNonIndexed() );
	unwrapUVs( box, { resolution: 64, padding: 2 } );
	box.geometry.setIndex( null );
	box.geometry.deleteAttribute( 'normal' );
	check( 'without normals', box, [ [ 64, 64 ] ] );

}

// nothing to stitch: a plane is one chart

{

	const plane = mesh( new THREE.PlaneGeometry( 1, 1, 2, 2 ) );
	unwrapUVs( plane, { resolution: 64 } );
	check( 'plane', plane, [ [ 64, 64 ] ] );

}

console.log( JSON.stringify( cases, null, '\t' ) );
