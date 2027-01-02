import { number, numbers, object } from '../describe.mjs';

export const binary = true;

// Writers of 3DS chunks and values.
const bytes = ( size, write ) => ( ...values ) => Buffer.concat( values.map( ( v ) => {

	const b = Buffer.alloc( size );
	b[ write ]( v );
	return b;

} ) );
const u8 = bytes( 1, 'writeUInt8' ), u16 = bytes( 2, 'writeUInt16LE' ), i16 = bytes( 2, 'writeInt16LE' );
const u32 = bytes( 4, 'writeUInt32LE' ), f32 = bytes( 4, 'writeFloatLE' );
const string = ( s ) => Buffer.from( `${ s }\0`, 'latin1' );
const sized = ( id, size, ...parts ) => Buffer.concat( [ u16( id ), u32( size ), ...parts ] );
const chunk = ( id, ...parts ) => {

	const data = Buffer.concat( parts );
	return sized( id, 6 + data.length, data );

};

const points = ( ...list ) => chunk( 0x4110, u16( list.length / 3 ), f32( ...list ) );
const quad = points( 0, 0, 0, 1, 0, 0, 1, 1, 0.5, 0, 1, 0 );
const uvs = chunk( 0x4140, u16( 4 ), f32( 0, 0, 1, 0, 1, 1, 0, 1 ) );
const group = ( name, ...faces ) => chunk( 0x4130, string( name ), u16( faces.length, ...faces ) );
const faces = ( ...groups ) => chunk( 0x4120, u16( 2, 0, 1, 2, 7, 0, 2, 3, 7 ), ...groups );
const matrix = chunk( 0x4160, f32( 0, 2, 0, - 1, 0, 0, 0, 0, 3, 4, 5, 6 ) );
const named = ( name, ...parts ) => chunk( 0x4000, string( name ), ...parts );
const mesh = ( name, ...parts ) => named( name, chunk( 0x4100, ...parts ) );
const rgb24 = ( ...c ) => chunk( 0x0011, u8( ...c ) );
const material = ( name, ...parts ) => chunk( 0xafff, chunk( 0xa000, string( name ) ), ...parts );
const map = ( id, ...parts ) => chunk( id, ...parts );
const mapName = ( name ) => chunk( 0xa300, string( name ) );
const file = ( ...parts ) => chunk( 0x4d4d, chunk( 0x0002, u32( 3 ) ), chunk( 0x3d3d, chunk( 0x3d3e, u32( 3 ) ), ...parts ) );

// Names are left out: the port's materials cannot carry one from a file.
function phong( m ) {

	const map = ( t ) => t && numbers( [ t.offset.x, t.offset.y, t.repeat.x, t.repeat.y ] );
	return {
		color: numbers( m.color ),
		specular: numbers( m.specular ),
		shininess: number( m.shininess ),
		opacity: number( m.opacity ),
		transparent: m.transparent,
		wireframe: m.wireframe,
		doubleSide: m.side === 2,
		additive: m.blending === 2,
		maps: [ map( m.map ), map( m.bumpMap ), map( m.alphaMap ), map( m.specularMap ) ],
	};

}

export const cases = async ( { addon, three } ) => {

	const { TDSLoader } = await addon( 'loaders/TDSLoader.js' );
	let requests;
	// No images under node: the request is what the loader decides.
	three.TextureLoader.prototype.load = function ( url ) {

		requests.push( this.path + url );
		return new three.Texture();

	};

	const parse = ( data, { resourcePath = '' } ) => {

		requests = [];
		const result = new TDSLoader().setResourcePath( resourcePath ).parse( data, 'base/' );
		const want = object( result );
		result.children.forEach( ( child, i ) => {

			want.children[ i ].rotation = numbers( [ child.rotation.x, child.rotation.y, child.rotation.z ] );
			want.children[ i ].materials = [ child.material ].flat().map( phong );

		} );
		return { group: want, requests };

	};

	const red = material( 'red', chunk( 0xa020, rgb24( 255, 0, 51 ) ) );
	const blue = material( 'blue', chunk( 0xa020, chunk( 0x0010, f32( 0, 0.25, 1 ) ) ) );
	const everything = material( 'every\u00e9',
		chunk( 0xa010, chunk( 0x0013, f32( 0.1, 0.2, 0.3 ) ) ),
		chunk( 0xa020, chunk( 0x0012, u8( 9, 8, 7 ) ) ),
		chunk( 0xa030, rgb24( 1, 2, 3 ) ),
		chunk( 0xa040, chunk( 0x0030, i16( 45 ) ) ),
		chunk( 0xa050, chunk( 0x0031, f32( 0.25 ) ) ),
		chunk( 0xa081 ), chunk( 0xa083 ), chunk( 0xa085 ), chunk( 0xa087, u8( 3 ) ),
		map( 0xa200, chunk( 0x0030, i16( 100 ) ), mapName( 'color.jpg' ), chunk( 0xa354, f32( 2 ) ), chunk( 0xa356, f32( 3 ) ), chunk( 0xa358, f32( 0.5 ) ), chunk( 0xa35a, f32( - 0.5 ) ) ),
		map( 0xa230, mapName( 'bump.jpg' ) ),
		map( 0xa210, mapName( 'alpha.jpg' ) ),
		map( 0xa204, mapName( 'specular.jpg' ) ) );
	const plain = mesh( 'quad', quad, faces(), uvs );

	return [
		{ name: 'portalgun', asset: 'models/3ds/portalgun/portalgun.3ds', options: { resourcePath: 'textures/' }, parse },
		{ name: 'plain', input: file( plain ), parse },
		{ name: 'every_material_property', input: file( everything, mesh( 'a', quad, faces( group( 'every\u00e9', 0, 1 ) ) ) ), parse },
		{ name: 'two_materials', input: file( red, blue, mesh( 'a', quad, faces( group( 'red', 0 ), group( 'blue', 1 ) ) ) ), parse },
		{ name: 'unknown_material_shifts_the_rest', input: file( red, blue, mesh( 'a', quad, faces( group( 'none', 0 ), group( 'red', 1 ), group( 'blue' ) ) ) ), parse },
		{ name: 'redefined_material', input: file( red, material( 'red' ), mesh( 'a', quad, faces( group( 'red', 0, 1 ) ) ) ), parse },
		{ name: 'material_after_mesh', input: file( mesh( 'a', quad, faces() ), red ), parse },
		{ name: 'two_face_arrays', input: file( red, blue, mesh( 'a', quad, faces( group( 'red', 0 ) ), faces( group( 'blue', 0 ) ) ) ), parse },
		{ name: 'matrix', input: file( mesh( 'a', quad, matrix, faces() ) ), parse },
		{ name: 'matrix_before_points', input: file( mesh( 'a', matrix, quad, faces() ) ), parse },
		{ name: 'singular_matrix', input: file( mesh( 'a', quad, chunk( 0x4160, f32( ...Array( 12 ).fill( 0 ) ) ), faces() ) ), parse },
		{ name: 'master_scale', input: file( chunk( 0x0100, f32( 0.5 ) ), plain ), parse },
		{ name: 'not_indexed', input: file( mesh( 'a', quad, uvs ) ), parse },
		{ name: 'no_points', input: file( mesh( 'a', faces() ) ), parse },
		{ name: 'several_objects', input: file( named( 'light', chunk( 0x4600, f32( 1, 2, 3 ) ) ), plain, plain ), parse },
		{ name: 'percentages', input: file( material( 'm', chunk( 0xa040, chunk( 0x7777 ) ), chunk( 0xa050, chunk( 0x0030, i16( - 20 ) ) ) ), mesh( 'a', quad, faces( group( 'm', 0 ) ) ) ), parse },
		{ name: 'unknown_color', input: file( material( 'm', chunk( 0xa020, chunk( 0x7777 ) ) ), mesh( 'a', quad, faces( group( 'm', 0 ) ) ) ), parse },
		{ name: 'material_library', input: chunk( 0x3daa, chunk( 0x3d3d, plain ) ), parse },
		{ name: 'other_magic', input: chunk( 0x1234, chunk( 0x3d3d, plain ) ), parse },
		// The chunk says four points; the file ends within the second.
		{ name: 'points_past_the_end', input: file( mesh( 'a', sized( 0x4110, 56, u16( 4 ), f32( 1, 2, 3, 4 ) ) ) ), parse },
		{ name: 'trailing_bytes', input: file( mesh( 'a', quad, faces(), Buffer.from( [ 1, 2 ] ) ) ), parse },
		{ name: 'offset_before_name', input: file( material( 'm', map( 0xa200, chunk( 0xa358, f32( 1 ) ) ) ) ), parse },
		{ name: 'missing_color', input: file( material( 'm', chunk( 0xa020 ) ) ), parse },
		{ name: 'faces_past_the_end', input: file( mesh( 'a', quad, sized( 0x4120, 100, u16( 9, 0, 1, 2, 7 ) ) ) ), parse },
		{ name: 'open_string', input: file( sized( 0x4000, 9, Buffer.from( 'abc' ) ) ), parse },
		{ name: 'empty', input: '', parse },
	];

};
