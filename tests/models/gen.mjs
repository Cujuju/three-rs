// Regenerates `oracle.json` from three.js' own `PLYLoader`, `STLLoader`,
// `XYZLoader`, `PCDLoader` and `MTLLoader`, so `tests/loaders_models.rs` grades
// the Rust loaders against the JavaScript ones.
//
//     node tests/models/gen.mjs         # THREE_JS_DIR, or ~/src/vendor/three.js
//
// As `tests/obj/gen.mjs` does, each loader is copied to a temp file with its
// 'three' import pointed at the built module. Vendor models are named by path
// and not copied in; synthetic inputs are stored in hex. Attributes are
// recorded as their array type, count and an FNV-1a-64 over their bytes with
// every NaN made the default one, plus their first bytes.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const THREE_DIR = process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const build = pathToFileURL( path.join( THREE_DIR, 'build/three.module.js' ) ).href;
const THREE = await import( build );

const tmp = fs.mkdtempSync( path.join( os.tmpdir(), 'models-oracle-' ) );

async function loader( name ) {

	const patched = path.join( tmp, `${ name }.mjs` );
	fs.writeFileSync( patched, fs.readFileSync( path.join( THREE_DIR, `examples/jsm/loaders/${ name }.js` ), 'utf8' )
		.replace( "from 'three'", `from '${ build }'` ) );
	return ( await import( pathToFileURL( patched ).href ) )[ name ];

}

const { PLYLoader, STLLoader, XYZLoader, PCDLoader, MTLLoader } = Object.fromEntries( await Promise.all(
	[ 'PLYLoader', 'STLLoader', 'XYZLoader', 'PCDLoader', 'MTLLoader' ].map( async ( name ) => [ name, await loader( name ) ] ) ) );

// Warnings and NaN bounding spheres are noise here.
console.log = console.warn = console.error = () => {};

const HEAD_BYTES = 72;

function fnv1a64( bytes ) {

	let h = 0xcbf29ce484222325n;
	const p = 0x100000001b3n;
	const m = ( 1n << 64n ) - 1n;
	for ( let i = 0; i < bytes.length; i ++ ) h = ( ( h ^ BigInt( bytes[ i ] ) ) * p ) & m;
	return h.toString( 16 ).padStart( 16, '0' );

}

function describeAttribute( attribute ) {

	const array = attribute.array.slice();
	if ( array instanceof Float32Array || array instanceof Float64Array ) {

		for ( let i = 0; i < array.length; i ++ ) if ( Number.isNaN( array[ i ] ) ) array[ i ] = NaN;

	}

	const bytes = Buffer.from( array.buffer, array.byteOffset, array.byteLength );
	return {
		array: array.constructor.name,
		itemSize: attribute.itemSize,
		normalized: attribute.normalized,
		count: attribute.count,
		hash: fnv1a64( bytes ),
		head: bytes.subarray( 0, HEAD_BYTES ).toString( 'hex' ),
	};

}

function describeGeometry( geometry ) {

	return {
		attributes: Object.fromEntries( Object.entries( geometry.attributes ).map( ( [ name, a ] ) => [ name, describeAttribute( a ) ] ) ),
		index: geometry.index === null ? null : describeAttribute( geometry.index ),
		groups: geometry.groups.map( ( g ) => [ g.start, g.count, g.materialIndex ] ),
	};

}

const describers = {
	ply( data, options ) {

		const loader = new PLYLoader();
		if ( options.propertyNames ) loader.setPropertyNameMapping( options.propertyNames );
		if ( options.customProperties ) loader.setCustomPropertyNameMapping( options.customProperties );
		return describeGeometry( loader.parse( data ) );

	},
	stl( data ) {

		const geometry = new STLLoader().parse( data );
		return {
			...describeGeometry( geometry ),
			alpha: geometry.hasColors ? geometry.alpha : null,
			groupNames: geometry.userData.groupNames || [],
		};

	},
	xyz( data ) {

		return describeGeometry( new XYZLoader().parse( new TextDecoder().decode( data ) ) );

	},
	pcd( data, options ) {

		const loader = new PCDLoader();
		if ( options.littleEndian !== undefined ) loader.littleEndian = options.littleEndian;
		const points = loader.parse( data );
		const { size, vertexColors, transparent, sizeAttenuation } = points.material;
		return { ...describeGeometry( points.geometry ), type: points.type, material: { size, vertexColors, transparent, sizeAttenuation } };

	},
	mtl( data, options ) {

		const loader = new MTLLoader();
		if ( options.materialOptions ) loader.setMaterialOptions( options.materialOptions );
		if ( options.resourcePath ) loader.setResourcePath( options.resourcePath );
		const creator = loader.parse( new TextDecoder().decode( data ), 'base/' );
		creator.getAsArray();
		const names = Object.keys( creator.materialsInfo );
		if ( options.create ) names.push( ...options.create );
		return { materials: names.map( ( name ) => describeMaterial( creator.create( name ), creator.getIndex( name ) ) ) };

	},
};

// Every texture the MTL files name is an empty one that remembers its URL.
THREE.DefaultLoadingManager.addHandler( /[^]*/, {
	load( url ) {

		const texture = new THREE.Texture();
		texture.name = url;
		return texture;

	},
} );

const MAPS = [ 'map', 'specularMap', 'emissiveMap', 'normalMap', 'bumpMap', 'displacementMap', 'alphaMap' ];
// JSON has no NaN.
const number = ( n ) => Number.isNaN( n ) ? 'NaN' : n;

function describeMaterial( m, index ) {

	const maps = {};
	for ( const slot of MAPS ) {

		const t = m[ slot ];
		if ( t ) maps[ slot ] = {
			url: t.name,
			repeat: t.repeat.toArray().map( number ),
			offset: t.offset.toArray().map( number ),
			wrap: [ t.wrapS, t.wrapT ],
			srgb: t.colorSpace === THREE.SRGBColorSpace,
		};

	}

	return {
		name: m.name,
		index: index === undefined ? null : index,
		side: m.side,
		color: m.color.toArray().map( number ),
		specular: m.specular.toArray().map( number ),
		emissive: m.emissive.toArray().map( number ),
		shininess: number( m.shininess ),
		opacity: number( m.opacity ),
		transparent: m.transparent,
		bumpScale: number( m.bumpScale ),
		displacementScale: number( m.displacementScale ),
		displacementBias: number( m.displacementBias ),
		maps,
	};

}

// A growable buffer for the binary inputs: `write( 'Float32', 1, true )`.
class Bytes {

	constructor( text = '' ) {

		this.parts = [ Buffer.from( text, 'latin1' ) ];

	}

	write( type, value, littleEndian = true ) {

		const view = new DataView( new ArrayBuffer( Number( type.match( /\d+/ )[ 0 ] ) / 8 ) );
		view[ `set${ type }` ]( 0, value, littleEndian );
		this.parts.push( Buffer.from( view.buffer ) );
		return this;

	}

	floats( ...values ) {

		for ( const v of values ) this.write( 'Float32', v );
		return this;

	}

	get buffer() {

		return Buffer.concat( this.parts );

	}

}

const ply = ( elements, body, format = 'ascii' ) => `ply\nformat ${ format } 1.0\n${ elements.join( '\n' ) }\nend_header\n${ body }`;
const vertex = ( count, type = 'float' ) => [ `element vertex ${ count }`, `property ${ type } x`, `property ${ type } y`, `property ${ type } z` ];
const face = ( count, ...properties ) => [ `element face ${ count }`, 'property list uchar int vertex_indices', ...properties ];
const QUAD = '0 0 0\n1 0 0\n1 1 0\n0 1 0\n';

function binaryPly( littleEndian ) {

	const b = new Bytes( ply( [
		'element vertex 3', 'property double x', 'property float y', 'property short z', 'property ushort red', 'property ushort green', 'property ushort blue', 'property char q',
		'element face 1', 'property list ushort uint vertex_index', 'property uchar flag', 'property list uchar float texcoord',
	], '', littleEndian ? 'binary_little_endian' : 'binary_big_endian' ) );
	for ( let i = 0; i < 3; i ++ ) {

		b.write( 'Float64', i + 0.1, littleEndian ).write( 'Float32', i / 3, littleEndian ).write( 'Int16', - i, littleEndian );
		for ( const c of [ 65535, 30000, 7 ] ) b.write( 'Uint16', c, littleEndian );
		b.write( 'Int8', - 5 );

	}

	b.write( 'Uint16', 3, littleEndian );
	for ( const i of [ 2, 0, 1 ] ) b.write( 'Uint32', i, littleEndian );
	b.write( 'Uint8', 9 ).write( 'Uint8', 6 );
	for ( let i = 0; i < 6; i ++ ) b.write( 'Float32', i / 7, littleEndian );
	return b.buffer;

}

function binaryStl( { header = '', faces = 2, declared = faces, attribute = () => 0, trailing = 0 } = {} ) {

	const b = new Bytes( header.padEnd( 80, '\0' ) ).write( 'Uint32', declared );
	for ( let f = 0; f < faces; f ++ ) {

		b.floats( 0, 0, 1 );
		for ( let v = 0; v < 9; v ++ ) b.floats( f * 10 + v / 3 );
		b.write( 'Uint16', attribute( f ) );

	}

	return Buffer.concat( [ b.buffer, Buffer.alloc( trailing ) ] );

}

const facet = ( n, a, b, c ) => ` facet normal ${ n }\n  outer loop\n   vertex ${ a }\n   vertex ${ b }\n   vertex ${ c }\n  endloop\n endfacet\n`;

const pcd = ( { fields = 'x y z', size = '4 4 4', type = 'F F F', count = '1 1 1', points = 'WIDTH 2\nHEIGHT 1\nPOINTS 2', data = 'ascii', eol = '\n', head = '# .PCD v.7\n' } ) =>
	[ `${ head }VERSION .7`, fields && `FIELDS ${ fields }`, size && `SIZE ${ size }`, type && `TYPE ${ type }`, count && `COUNT ${ count }`, points, `DATA ${ data }`, '' ]
		.filter( ( line, i, all ) => line || i === all.length - 1 ).join( '\n' ).replaceAll( '\n', eol );

const RICH = {
	fields: 'x y z rgb normal_x normal_y normal_z intensity label ring',
	size: '4 8 2 4 4 4 4 1 4 1',
	type: 'F F I F F F F U U U',
	count: '1 1 1 1 1 1 1 1 1 3',
};

function binaryPcd( littleEndian ) {

	const b = new Bytes( pcd( { ...RICH, data: 'binary' } ) );
	for ( let i = 0; i < 2; i ++ ) {

		b.write( 'Float32', i + 0.5, littleEndian ).write( 'Float64', i / 3, littleEndian ).write( 'Int16', - 300 - i, littleEndian );
		for ( const c of [ 10, 100 + i, 250, 0 ] ) b.write( 'Uint8', c );
		for ( const n of [ 0, 0.6, 0.8 ] ) b.write( 'Float32', n, littleEndian );
		b.write( 'Uint8', 200 + i ).write( 'Uint32', 4000000000 + i, littleEndian );
		for ( let k = 0; k < 3; k ++ ) b.write( 'Uint8', k );

	}

	return b.buffer;

}

// 24 bytes: a literal run of 4, then a back reference of 20 over it.
function compressedPcd( { body = [ 3, 0, 0, 128, 63, 7 << 5, 11, 3 ], compressed = body.length, decompressed = 24, header = {} } = {} ) {

	const b = new Bytes( pcd( { data: 'binary_compressed', ...header } ) ).write( 'Uint32', compressed ).write( 'Uint32', decompressed );
	for ( const byte of body ) b.write( 'Uint8', byte );
	return b.buffer;

}

const model = ( file ) => ( { file: `examples/models/${ file }` } );

const cases = {
	ply: {
		dolphins: model( 'ply/ascii/dolphins.ply' ),
		dolphins_colored: model( 'ply/ascii/dolphins_colored.ply' ),
		dolphins_be: model( 'ply/binary/dolphins_be.ply' ),
		dolphins_le: model( 'ply/binary/dolphins_le.ply' ),
		lucy: model( 'ply/binary/Lucy100k.ply' ),
		polygons: ply( [ ...vertex( 5 ), ...face( 3 ) ], QUAD + '-1 1 0\n4 0 1 2 3\n5 0 1 2 3 4\n3 0 2 4\n' ),
		attributes: ply( [ 'comment made up', 'obj_info x', 'element vertex 2', ...[ 'float posx', 'float posy', 'float posz', 'float nx', 'float ny', 'float nz', 'float s', 'float t', 'uchar red', 'uchar green', 'uchar blue' ].map( ( p ) => `property ${ p }` ) ],
			'0 1 2 0 0 1 0.25 0.75 255 128 7\n3 4 5 0 1 0 1e-3 .5 0 1 300\n' ),
		float_colors: ply( [ ...vertex( 1 ), 'property float r', 'property float g', 'property float b' ], '0 1 2 0.5 0.01 1.5\n' ),
		double_and_int: ply( [ ...vertex( 1, 'double' ), 'property short nx', 'property short ny', 'property short nz', 'property int u', 'property int v' ], '0.1 1e300 2 0x10 -40000 3 5 6\n' ),
		face_uv_and_color: ply( [ ...vertex( 4 ), ...face( 2, 'property list uchar float texcoord', 'property uchar red', 'property uchar green', 'property uchar blue' ) ],
			QUAD + '4 0 1 2 3 8 0 0 1 0 1 1 0 1 255 100 3\n3 0 1 2 6 .1 .2 .3 .4 .5 .6 0 50 200\n' ),
		face_color_of_dropped_polygon: ply( [ ...vertex( 5 ), ...face( 2, 'property float red', 'property float green', 'property float blue' ) ],
			QUAD + '-1 1 0\n5 0 1 2 3 4 .5 .5 .5\n3 0 1 2 .1 .2 .3\n' ),
		index_past_the_end: ply( [ ...vertex( 4 ), ...face( 1, 'property uchar red', 'property uchar green', 'property uchar blue' ) ], QUAD + '3 0 1 9 1 2 3\n' ),
		large_index: ply( [ ...vertex( 4 ), ...face( 1 ) ], QUAD + '3 0 1 65535\n' ),
		mapped: { text: ply( [ 'element vertex 2', ...[ 'float a', 'float b', 'float c', 'uchar k1', 'uchar k2', 'uchar m1', 'uint8 m2' ].map( ( p ) => `property ${ p }` ) ], '1 2 3 4 5 6 7\n8 9 10 11 12 13 14\n' ),
			options: { propertyNames: { a: 'x', b: 'y', c: 'z' }, customProperties: { same: [ 'k1', 'k2' ], mixed: [ 'm1', 'm2' ], missing: [ 'k1', 'nope' ], none: [ 'nope' ] } } },
		duplicate_names: ply( [ 'element vertex 1', 'property int x', 'property float x', 'property float y', 'property float z' ], '1 2.5 3 4\n' ),
		other_elements: ply( [ 'element material 2', 'property int a', 'property list uchar int b', ...vertex( 1 ), 'element edge 0' ], '1 2 3 4 5 0 7 8 9\n' ),
		truncated: ply( [ ...vertex( 3 ), ...face( 1 ) ], '0 0 0 1 1 1 2 2\n' ),
		empty_body: ply( vertex( 3 ), '' ),
		crlf: ply( [ ...vertex( 4 ), ...face( 1 ) ], QUAD + '3 0 1 2\n' ).replaceAll( '\n', '\r\n' ),
		cr: ply( [ ...vertex( 4 ), ...face( 1 ) ], QUAD + '3 0 1 2\n' ).replaceAll( '\n', '\r' ),
		no_header: 'plop',
		unknown_type_unused: ply( [ 'element vertex 1', 'property bool flag', 'property float x', 'property float y', 'property float z' ], '1 2 3 4\n' ),
		unknown_type_position: ply( vertex( 1, 'half' ), '1 2 3\n' ),
		list_position: ply( [ 'element vertex 1', 'property list uchar int x', 'property float y', 'property float z' ], '1 2 3 4\n' ),
		property_before_element: ply( [ 'property float x' ], '1\n' ),
		face_without_indices: ply( [ ...vertex( 1 ), 'element face 1', 'property int id' ], '0 0 0 1\n' ),
		binary_be: binaryPly( false ),
		binary_le: binaryPly( true ),
		binary_truncated: binaryPly( true ).subarray( 0, - 1 ),
		binary_crlf: Buffer.concat( [ Buffer.from( ply( vertex( 1 ), '', 'binary_little_endian' ).replaceAll( '\n', '\r\n' ) ), new Bytes().floats( 1, 2, 3 ).buffer ] ),
	},
	stl: {
		...Object.fromEntries( [ 'ascii/pr2_head_pan', 'ascii/pr2_head_tilt', 'ascii/slotted_disk', 'binary/colored', 'binary/pr2_head_pan', 'binary/pr2_head_tilt' ].map( ( f ) => [ f, model( `stl/${ f }.stl` ) ] ) ),
		two_solids: `solid one two\n${ facet( '0 0 1', '0 0 0', '1 0 0', '0 1 0' ) }endsolid one two\nsolid\n${ facet( '1e0 -.5 +2', '1 2 3', '4 5 6', '7 8 9' ) }${ facet( '0 1 0', '1 1 1', '2 2 2', '3 3 3' ) }endsolid\n`,
		crlf: `solid a\r\n${ facet( '0 0 1', '0 0 0', '1 0 0', '0 1 0' ) }endsolid a\r\n`.replaceAll( /\r?\n/g, '\r\n' ),
		malformed_facets: `solid bad\n facet normal 0 0\n outer loop\n vertex 1 2 3\n vertex 4 x 6\n endloop\n endfacet\n${ facet( '0 0 1', '0 0 0', '1 0 0', '0 1 0' ) }endsolid bad\n`,
		unterminated: `solid a\n${ facet( '0 0 1', '0 0 0', '1 0 0', '0 1 0' ) }`,
		no_solid: 'hello '.repeat( 20 ),
		short: 'solid a\nendsolid a\n',
		binary: binaryStl(),
		binary_solid_header: binaryStl( { header: 'solid in name only' } ),
		binary_colors: binaryStl( { header: 'xxCOLOR=\xff\x80\x10\x80MATERIAL', attribute: ( f ) => f ? 0x8000 : ( 3 << 10 | 17 << 5 | 30 ) } ),
		binary_missing_facets: binaryStl( { faces: 1, declared: 2 } ),
		binary_trailing: binaryStl( { trailing: 7 } ),
	},
	xyz: {
		helix: model( 'xyz/helix_201.xyz' ),
		mixed: '# comment\n1 2 3\n\n  4\t5 6  \n1 2 3 4\n7 8 9 255 128 0\r\nx 1e2 -.5\n',
		empty: '',
	},
	pcd: {
		simple: model( 'pcd/ascii/simple.pcd' ),
		zaghetto: model( 'pcd/binary/Zaghetto.pcd' ),
		zaghetto_8bit: model( 'pcd/binary/Zaghetto_8bit.pcd' ),
		pcl_logo: model( 'pcd/binary_compressed/pcl_logo.pcd' ),
		ascii_all: pcd( RICH ) + '1 2 3 4.2108e+06 0 0 1 7.5 12 0 0 0\n\n4 5 6 nan 0 1 0 8 0x1f\n',
		ascii_integer_rgb: pcd( { fields: 'x y z rgb', size: '4 4 4 4', type: 'F F F U', count: '1 1 1 1' } ) + '1 2 3 16711935\n1 2 3 -1\n',
		ascii_crlf: pcd( { eol: '\r\n' } ) + '1 2 3\r\n4 5 6\r\n\r\n',
		ascii_no_count: pcd( { count: '' } ).toLowerCase() + '1 2 3\n4 5 6\n',
		ascii_unicode_comment: Buffer.from( pcd( { head: '# caf\u00e9 \u{1f600}\n' } ) + '1 2 3\n4 5 6\n' ),
		ascii_rgb_without_type: pcd( { fields: 'rgb', type: '' } ) + '1\n',
		ascii_no_y: pcd( { fields: 'x z' } ) + '1 2\n',
		no_data: 'FIELDS x y z\n',
		data_first: 'DATA ascii\n1 2 3\n',
		unknown_data: pcd( { data: 'zip' } ) + 'abc',
		binary_all: binaryPcd( true ),
		binary_big_endian: { bytes: binaryPcd( false ), options: { littleEndian: false } },
		binary_width_height: new Bytes( pcd( { data: 'binary', points: 'WIDTH 2\nHEIGHT 1' } ) ).floats( 1, 2, 3, 4, 5, 6 ).buffer,
		binary_short: new Bytes( pcd( { data: 'binary' } ) ).floats( 1, 2, 3, 4, 5 ).buffer,
		binary_no_size: new Bytes( pcd( { data: 'binary', size: '' } ) ).floats( 1, 2, 3, 4, 5, 6 ).buffer,
		binary_no_type: new Bytes( pcd( { data: 'binary', type: '' } ) ).floats( 1, 2, 3, 4, 5, 6 ).buffer,
		binary_unknown_type: new Bytes( pcd( { data: 'binary', type: 'F Q F' } ) ).floats( 1, 2, 3, 4, 5, 6 ).buffer,
		binary_missing_y: new Bytes( pcd( { data: 'binary', fields: 'x z', size: '4 4', type: 'F F', count: '1 1' } ) ).floats( 1, 2, 3, 4 ).buffer,
		compressed: compressedPcd(),
		compressed_small_output: compressedPcd( { decompressed: 20 } ),
		compressed_bad_reference: compressedPcd( { body: [ 3, 0, 0, 128, 63, 1 << 5, 9 ] } ),
		compressed_cut_literal: compressedPcd( { body: [ 9, 1, 2 ] } ),
		compressed_empty: compressedPcd( { body: [] } ),
		compressed_short: compressedPcd( { compressed: 40 } ),
	},
	mtl: {
		female02: model( 'obj/female02/female02.mtl' ),
		male02: model( 'obj/male02/male02.mtl' ),
		walt: model( 'obj/walt/WaltHead.mtl' ),
		everything: [
			'Kd 9 9 9', 'newmtl first', 'Ns 5', 'newmtl maps', 'Ka 1 1 1', 'Kd 0.5 0.25 1', 'Ks 0.1 0.2', 'Ke 0 1 0', 'Ns 96.5', 'illum 2', 'd 0.5', 'map_Kd other.png', 'map_Kd -s 2 3 1 -o 0.5 0.25 0 my file.png',
			'map_Ks spec.png', 'map_Ke HTTPS://example.com/e.png', 'norm n.png', 'bump -bm 0.3 b.png', 'map_bump second.png', 'disp -mm 0.1 2.5 d.png', 'map_d a.png',
			'newmtl 10', 'Tr 0.25', 'KD\t1 1 1', 'newmtl 2', 'Tr 0', 'd 1', 'Kd', 'Ns', 'newmtl clear', '# comment', 'd 0.1', 'Tr 0.3', 'map_Kd -s 2', 'newmtl first', 'Kd 1 0 0', 'newmtl', 'Kd 0 0 0', 'newmtl 007', 'Ns abc', 'd x',
		].join( '\r\n' ),
		options: { text: 'newmtl a\nKd 255 0 128\nKs 0 0 0\nKe 0 0 0\nTr 0.75\nmap_Kd a.png\nnewmtl b\nKd 0 0 0\n', options: { materialOptions: { side: THREE.DoubleSide, wrap: THREE.ClampToEdgeWrapping, normalizeRGB: true, ignoreZeroRGBs: true, invertTrProperty: true }, resourcePath: 'res/', create: [ 'unknown' ] } },
		empty: '',
	},
};

const oracle = {};
for ( const [ format, inputs ] of Object.entries( cases ) ) {

	oracle[ format ] = {};
	for ( const [ name, input ] of Object.entries( inputs ) ) {

		const { file, options } = input;
		const bytes = file ? fs.readFileSync( path.join( THREE_DIR, file ) ) : Buffer.from( input.bytes || input.text || ( typeof input === 'string' || Buffer.isBuffer( input ) ? input : '' ) );
		let result;
		try {

			result = describers[ format ]( new Uint8Array( bytes ).buffer, options || {} );

		} catch ( e ) {

			result = { error: String( e ) };

		}

		oracle[ format ][ name ] = { ...( file ? { file } : { hex: bytes.toString( 'hex' ) } ), ...( options && { options } ), result };

	}

}

fs.writeFileSync( new URL( './oracle.json', import.meta.url ), JSON.stringify( oracle, null, '\t' ) + '\n' );
fs.rmSync( tmp, { recursive: true } );
