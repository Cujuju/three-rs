// Regenerates `oracle.json` from three.js' own `OBJLoader`, so
// `tests/loaders_obj.rs` grades the Rust loader against the JavaScript one
// rather than against itself.
//
//     node tests/obj/gen.mjs            # THREE_JS_DIR, or ~/src/vendor/three.js
//
// `parse()` is pure string work, so it runs under node. `OBJLoader.js`
// imports from the bare specifier 'three', which node cannot resolve inside
// the vendor checkout, so it is copied to a temp file with that one import
// rewritten to the built module (as `tests/lut/gen.mjs` does). Nothing in the
// vendor tree is touched.
//
// Besides `models/obj/tree.obj` (the outline page's model), a handful of
// synthetic inputs pin down the quirks the port reproduces: n-gon fans,
// missing normals and uvs, negative and out-of-range indices, vertex colours,
// `o` / `g` / `usemtl` / `s` bookkeeping, CRLF and `\` continuations, and
// malformed numbers. Each attribute is recorded as its count plus an FNV-1a-64
// over its `Float32Array` bytes and its first values as bit patterns, so NaN
// survives JSON.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const THREE = process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const build = pathToFileURL( path.join( THREE, 'build/three.module.js' ) ).href;

const tmp = fs.mkdtempSync( path.join( os.tmpdir(), 'obj-oracle-' ) );
async function loader( name ) {

	const patched = path.join( tmp, `${ name }.mjs` );
	fs.writeFileSync( patched, fs.readFileSync( path.join( THREE, `examples/jsm/loaders/${ name }.js` ), 'utf8' )
		.replace( "from 'three'", `from '${ build }'` ) );
	return ( await import( pathToFileURL( patched ).href ) )[ name ];

}

const OBJLoader = await loader( 'OBJLoader' );
const MTLLoader = await loader( 'MTLLoader' );
const { DefaultLoadingManager, Texture } = await import( build );

// An MTL file's textures are not read.
DefaultLoadingManager.addHandler( /[^]*/, { load: () => new Texture() } );

// `console.warn` for skipped lines is noise here.
console.warn = () => {};

// FNV-1a 64 over bytes.
function fnv1a64( bytes ) {

	let h = 0xcbf29ce484222325n;
	const p = 0x100000001b3n;
	const m = ( 1n << 64n ) - 1n;
	for ( let i = 0; i < bytes.length; i ++ ) h = ( ( h ^ BigInt( bytes[ i ] ) ) * p ) & m;
	return h.toString( 16 ).padStart( 16, '0' );

}

function describe( text, label, mtl ) {

	const objLoader = new OBJLoader();
	if ( mtl !== undefined ) objLoader.setMaterials( new MTLLoader().parse( mtl, '' ) );
	const group = objLoader.parse( text );
	return {
		materialLibraries: group.materialLibraries,
		meshes: group.children.map( ( mesh ) => {

			const geometry = mesh.geometry;
			const attributes = {};
			for ( const name of Object.keys( geometry.attributes ) ) {

				const array = geometry.attributes[ name ].array;
				const words = new Uint32Array( array.buffer, array.byteOffset, array.length );
				const bytes = Buffer.alloc( array.byteLength );
				const head = [];
				for ( let i = 0; i < words.length; i ++ ) {

					// The sign of the default NaN from -Infinity - -Infinity in
					// the malformed face's normal.z depends on the CPU.
					let word = words[ i ];
					if ( label === 'malformed_numbers' && name === 'normal' && i % 3 === 2 && word === 0xffc00000 ) word = 0x7fc00000;
					// Newer V8s write `undefined` as this NaN, older ones as the default.
					if ( word === 0xfff7ffff ) word = 0x7fc00000;
					bytes.writeUInt32LE( word, i * 4 );
					if ( i < 18 ) head.push( word );

				}

				attributes[ name ] = {
					count: geometry.attributes[ name ].count,
					hash: fnv1a64( bytes ),
					head,
				};

			}

			const materials = Array.isArray( mesh.material ) ? mesh.material : [ mesh.material ];
			return {
				type: mesh.type,
				name: mesh.name,
				attributes,
				groups: geometry.groups.map( ( g ) => [ g.start, g.count, g.materialIndex ] ),
				materials: materials.map( ( m ) => ( {
					type: m.type,
					name: m.name,
					flatShading: m.flatShading === true,
					vertexColors: m.vertexColors,
					color: m.color.toArray(),
					opacity: m.opacity,
					transparent: m.transparent,
					hasMap: Boolean( m.map ),
					...( m.isPointsMaterial && { size: m.size, sizeAttenuation: m.sizeAttenuation } ),
				} ) ),
			};

		} ),
	};

}

const synthetic = {
	quad_fan: 'v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv -1 1 0\nf 1 2 3 4 5\n',
	face_normals_and_uvs: 'v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0.25 0.75\nvt 1 0\nvt 0 1\nvn 0 0 1\nf 1/1 2/2 3/3\nf 1//1 2//1 3//1\nf 3 2 1\n',
	negative_and_missing: 'v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\nf 1 2 9\nf 1/4/2 2/1/1 3\n',
	vertex_colors: 'v 0 0 0 1 0.5 0\nv 1 0 0 0.2 0.2 0.2\nv 0 1 0\nf 1 2 3\n',
	objects_and_materials: '# comment\nmtllib a.mtl\nmtllib b c.mtl\no first\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl red\nf 1 2 3\nusemtl blue\ns off\nf 1 2 3\nf 3 2 1\ng second\nf 1 2 3\nusemtl green\ns 1\nf 2 3 1\ng empty\no\nusemtl tail\nf 1 2 3\n',
	crlf_and_continuation: 'v 0 0 0\r\nv 1 \\\n0 0\r\nv 0 1 0\r\n  \tf 1 2 3\r\n',
	malformed_numbers: 'v 1e1 .5 -x\nv 1.5.5 2abc +3\nv Infinity -Infinity 0\nf 1 2 3\nusemap foo\n\0\ns\n',
	lines: 'v 0 0 0\nv 1 0 0 1 0 0\nv 0 1 0\nvt 0.5 0.25\no path\nusemtl wire\nl 1 2\nl 2/1 3/1 -3/\nl 1  2\nl 1 x\nl /1 3\n',
	points: 'v 0 0 0 1 0 0\nv 1 0 0\nv 0 1 0 0 1 0\no dots\np 1 2 -1\np 9\n',
	lines_after_faces: 'v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 1\nf 1/1 2/1 3/1\nusemtl b\nl 1/1 2/1\n',
	line_and_point_groups: 'v 0 0 0\nv 1 0 0\nusemtl a\nl 1 2\nusemtl b\nl 2 1\no next\nusemtl a\np 1\nusemtl c\np 2\n',
	line_material_reused_by_a_mesh: 'v 0 0 0\nv 1 0 0\nv 0 1 0\no a\nl 1 2\no b\nf 1 2 3\n',
	vertices_only: 'v 0 0 0\nv 1 2 3\n',
	colored_vertices_only: 'v 0 0 0 1 0.5 0\nv 1 2 3\n',
	smooth_of_an_overwritten_material: 'v 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl a\nf 1 2 3\ns off\no next\nusemtl b\nf 1 2 3\n',
	empty: '# nothing\n',
	usemtl_before_faces: 'v 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl a\nusemtl b\nf 1 2 3\n',
};

const library = {
	mtl: 'newmtl red\nKd 1 0 0\nd 0.5\nmap_Kd red.png\nnewmtl blue\nKd 0 0 1\n',
	text: 'v 0 0 0 1 1 1\nv 1 0 0\nv 0 1 0\nusemtl red\nf 1 2 3\nusemtl nope\nf 1 2 3\no lines\nusemtl red\nl 1 2\nusemtl blue\nl 1 2\no points\nusemtl red\np 1 2\no plain\nusemtl blue\ns off\nf 1 2 3\n',
};

const read = ( file ) => fs.readFileSync( path.join( THREE, 'examples/models/obj', file ), 'utf8' );
const models = {
	'cerberus/Cerberus.obj': undefined,
	'female02/female02.obj': 'female02/female02.mtl',
	'female02/female02_vertex_colors.obj': undefined,
	'male02/male02.obj': 'male02/male02.mtl',
	'ninja/ninjaHead_Low.obj': undefined,
	'walt/WaltHead.obj': 'walt/WaltHead.mtl',
};

const oracle = {
	tree: describe( read( 'tree.obj' ) ),
	models: Object.fromEntries( Object.entries( models ).map( ( [ obj, mtl ] ) => [ obj, { mtl, ...describe( read( obj ), obj, mtl && read( mtl ) ) } ] ) ),
	library: { ...library, ...describe( library.text, 'library', library.mtl ) },
	synthetic: Object.fromEntries( Object.entries( synthetic ).map( ( [ name, text ] ) => [ name, { text, ...describe( text, name ) } ] ) ),
};

fs.writeFileSync( new URL( './oracle.json', import.meta.url ), JSON.stringify( oracle, null, '\t' ) + '\n' );
fs.rmSync( tmp, { recursive: true } );
