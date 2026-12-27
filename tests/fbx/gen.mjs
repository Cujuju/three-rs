// Regenerates `oracle.json` from three.js' own `FBXLoader`, so
// `tests/loaders_fbx.rs` grades the Rust loader against the JavaScript one
// rather than against itself.
//
//     node tests/fbx/gen.mjs            # THREE_JS_DIR, or ~/src/vendor/three.js
//
// `parse()` of an untextured file is pure CPU work, so it runs under node.
// The loader is imported in place: the checkout is a package named `three`,
// so its `from 'three'` resolves to its own build. Nothing in the vendor tree
// is touched.
//
// Besides `models/fbx/stanford-bunny.fbx` (the sss materials page's model),
// synthetic files cover what the bunny does not: n-gons, the mapping types,
// indexed layers, material groups and their sanitization, vertex colours on a
// shared material, the transform formula with its inherit types, pivots and
// rotation orders, and the global settings. Each attribute is recorded as its
// count plus an FNV-1a-64 over its `Float32Array` bytes and its first values
// as bit patterns, so NaN survives JSON.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const THREE = process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const { FBXLoader } = await import( pathToFileURL( path.join( THREE, 'examples/jsm/loaders/FBXLoader.js' ) ).href );

// The Z-up and negative-index warnings are noise here.
console.warn = () => {};

// FNV-1a 64 over bytes.
function fnv1a64( bytes ) {

	let h = 0xcbf29ce484222325n;
	const p = 0x100000001b3n;
	const m = ( 1n << 64n ) - 1n;
	for ( let i = 0; i < bytes.length; i ++ ) h = ( ( h ^ BigInt( bytes[ i ] ) ) * p ) & m;
	return h.toString( 16 ).padStart( 16, '0' );

}

function describeMaterial( m ) {

	return {
		type: m.type,
		color: m.color.toArray(),
		emissive: m.emissive.toArray(),
		emissiveIntensity: m.emissiveIntensity,
		opacity: m.opacity,
		transparent: m.transparent,
		reflectivity: m.reflectivity,
		bumpScale: m.bumpScale,
		vertexColors: m.vertexColors,
		...( m.isMeshPhongMaterial ? { shininess: m.shininess, specular: m.specular.toArray() } : {} ),
	};

}

function describe( object ) {

	const out = {
		type: object.type,
		name: object.name,
		originalName: object.userData.originalName ?? null,
		unitScaleFactor: object.userData.unitScaleFactor ?? null,
		position: object.position.toArray(),
		quaternion: object.quaternion.toArray(),
		scale: object.scale.toArray(),
	};

	if ( object.isLight ) {

		out.color = object.color.toArray();
		out.intensity = object.intensity;

	}

	if ( object.isMesh ) {

		const { attributes, groups } = object.geometry;
		out.attributes = {};
		for ( const name of Object.keys( attributes ) ) {

			const { array, count } = attributes[ name ];
			out.attributes[ name ] = {
				count,
				hash: fnv1a64( new Uint8Array( array.buffer, array.byteOffset, array.byteLength ) ),
				head: Array.from( new Uint32Array( array.buffer, array.byteOffset, Math.min( array.length, 18 ) ) ),
			};

		}

		out.groups = groups.map( ( g ) => [ g.start, g.count, g.materialIndex ] );
		out.array = Array.isArray( object.material );
		out.materials = [ object.material ].flat().map( describeMaterial );

	}

	out.children = object.children.map( describe );
	return out;

}

// --- synthetic files -------------------------------------------------------

const file = ( { settings = '', objects, connections } ) => `; FBX 7.5.0 project file
FBXHeaderExtension:  {
	FBXHeaderVersion: 1003
	FBXVersion: 7500
}
GlobalSettings:  {
	Version: 1000
	Properties70:  {
${ settings }	}
}

; Object properties
;------------------------------------------------------------------

Objects:  {
${ objects }}

Connections:  {
${ connections.map( ( [ from, to, ...rest ] ) => `	;a comment\n	C: "${ rest.length ? 'OP' : 'OO' }",${ from },${ to }${ rest.map( ( r ) => `, "${ r }"` ).join( '' ) }\n` ).join( '\n' ) }}
`;

const properties = ( rows ) => `		Properties70:  {
${ rows.map( ( [ name, type, ...value ] ) => `			P: "${ name }", "${ type }", "", "A",${ value.join( ',' ) }\n` ).join( '' ) }		}
`;

const model = ( id, name, type, rows = [] ) => `	Model: ${ id }, "Model::${ name }", "${ type }" {
		Version: 232
${ properties( rows ) }		Culling: "CullingOff"
	}
`;

const material = ( id, shading, rows = [] ) => `	Material: ${ id }, "Material::m${ id }", "" {
		ShadingModel: "${ shading }"
${ properties( rows ) }	}
`;

const array = ( name, values, indent = '\t\t' ) => `${ indent }${ name }: *${ values.length } {
${ indent }	a: ${ values.join( ',' ) }
${ indent }}
`;

const layer = ( name, index, mapping, reference, arrays ) => `		${ name }: ${ index } {
			Version: 101
			Name: ""
			MappingInformationType: "${ mapping }"
			ReferenceInformationType: "${ reference }"
${ Object.entries( arrays ).map( ( [ key, values ] ) => array( key, values, '\t\t\t' ) ).join( '' ) }		}
`;

const geometry = ( id, vertices, indices, layers = '' ) => `	Geometry: ${ id }, "Geometry::", "Mesh" {
${ array( 'Vertices', vertices ) }${ array( 'PolygonVertexIndex', indices ) }${ layers }	}
`;

// A cube of quads, with a concave pentagon standing on it.
const cube = [ - 1, - 1, - 1, 1, - 1, - 1, 1, 1, - 1, - 1, 1, - 1, - 1, - 1, 1, 1, - 1, 1, 1, 1, 1, - 1, 1, 1 ];
const quads = [ 0, 3, 2, - 2, 4, 5, 6, - 8, 0, 1, 5, - 5, 2, 3, 7, - 7, 1, 2, 6, - 6, 0, 4, 7, - 4 ];
const faceNormals = [ 0, 0, - 1, 0, 0, 1, 0, - 1, 0, 0, 1, 0, 1, 0, 0, - 1, 0, 0 ];
const triangle = [ 0, 0, 0, 1, 0, 0, 0, 1, 0 ];

const synthetic = {

	layers_and_groups: file( {
		objects: geometry( 10, [ ...cube, 0, 1, 0, 2, 1, 0, 2, 3, 0, 1, 1.5, 0, 0, 3, 0 ], [ ...quads, 8, 9, 10, 11, - 13 ],
			layer( 'LayerElementNormal', 0, 'ByPolygon', 'Direct', { Normals: [ ...faceNormals, 0, 0, 1 ] } )
			+ layer( 'LayerElementColor', 0, 'ByVertice', 'IndexToDirect', { Colors: [ 1, 0.5, 0, 1, 0.2, 0.2, 0.8, 1 ], ColorIndex: [ 0, 1, 0, 1, 1, 0, 1, 0, 0, 0, 1, 1, 0 ] } )
			+ layer( 'LayerElementUV', 0, 'ByPolygonVertex', 'IndexToDirect', { UV: [ 0, 0, 1, 0, 1, 1, 0, 1, 0.5, 0.25 ], UVIndex: [ ...Array( 6 ).fill( [ 0, 1, 2, 3 ] ).flat(), 0, 1, 2, 4, 3 ] } )
			+ layer( 'LayerElementUV', 1, 'ByVertice', 'Direct', { UV: Array.from( { length: 26 }, ( _, i ) => i / 26 ) } )
			+ layer( 'LayerElementMaterial', 0, 'ByPolygon', 'IndexToDirect', { Materials: [ 0, 0, 1, 1, - 1, 1, 0 ] } ) )
			+ model( 20, 'Two parts.[a] b', 'Mesh' )
			+ material( 30, 'Phong', [ [ 'DiffuseColor', 'Color', 0.8, 0.4, 0.2 ], [ 'SpecularColor', 'Color', 0.3, 0.3, 0.3 ], [ 'EmissiveColor', 'Color', 0.1, 0, 0.5 ], [ 'EmissiveFactor', 'Number', 0.25 ], [ 'Shininess', 'double', 12.5 ], [ 'ReflectionFactor', 'Number', 0.5 ], [ 'BumpFactor', 'double', 2 ] ] )
			+ material( 31, 'lambert', [ [ 'Diffuse', 'Vector3D', 0.1, 0.9, 0.3 ], [ 'TransparencyFactor', 'Number', 0.75 ], [ 'Shininess', 'double', 3 ] ] )
			+ material( 32, 'phong' ),
		connections: [ [ 20, 0 ], [ 10, 20 ], [ 31, 20 ], [ 30, 20 ] ],
	} ),

	group_past_the_materials: file( {
		objects: geometry( 10, [ ...triangle, 1, 1, 0 ], [ 0, 1, - 3, 1, 3, - 3, 0, 3, - 2 ],
			layer( 'LayerElementMaterial', 0, 'ByPolygon', 'IndexToDirect', { Materials: [ 0, 5, 1 ] } ) )
			+ geometry( 11, triangle, [ 0, 1, - 3, 2, 1, - 1 ],
				layer( 'LayerElementMaterial', 0, 'ByPolygon', 'IndexToDirect', { Materials: [ 0, 1 ] } ) )
			+ model( 20, 'array', 'Mesh' ) + model( 21, 'single', 'Mesh' ) + model( 22, 'none', 'Mesh' )
			+ material( 30, 'phong', [ [ 'Opacity', 'double', 0.5 ] ] ) + material( 31, 'unheard of' ),
		connections: [ [ 20, 0 ], [ 21, 0 ], [ 22, 0 ], [ 10, 20 ], [ 30, 20 ], [ 31, 20 ], [ 11, 21 ], [ 30, 21 ], [ 11, 22 ] ],
	} ),

	shared_colored_material: file( {
		objects: geometry( 10, triangle, [ 0, 1, - 3 ],
			layer( 'LayerElementNormal', 0, 'ByVertice', 'IndexToDirect', { Normals: [ 0, 0, 1, 0, 1, 0 ], NormalsIndex: [ 0, 1, 0 ] } ) )
			+ geometry( 11, triangle, [ 0, 1, - 3 ],
				layer( 'LayerElementColor', 0, 'AllSame', 'IndexToDirect', { Colors: [ 0.25, 0.5, 0.75, 1 ], ColorIndex: [ 0 ] } )
				+ layer( 'LayerElementMaterial', 0, 'NoMappingInformation', 'Direct', { Materials: [ 0 ] } ) )
			+ model( 20, 'plain', 'Mesh' ) + model( 21, 'colored', 'Mesh' ) + model( 22, 'colored without a material', 'Mesh' )
			+ material( 30, 'phong' ),
		connections: [ [ 20, 0 ], [ 21, 0 ], [ 22, 0 ], [ 10, 20 ], [ 30, 20 ], [ 11, 21 ], [ 30, 21 ], [ 11, 22 ] ],
	} ),

	// Ids past 2^32 keep the file's order, the others are sorted before them.
	transforms: file( {
		settings: '		P: "UpAxis", "int", "Integer", "",2\n		P: "UnitScaleFactor", "double", "Number", "",2.54\n		P: "AmbientColor", "ColorRGB", "Color", "",0.5,0.25,0\n',
		objects: geometry( 10, cube, quads, layer( 'LayerElementNormal', 0, 'ByPolygon', 'Direct', { Normals: faceNormals } ) )
			+ model( 99999999999, 'late', 'Null', [ [ 'Lcl Translation', 'Lcl Translation', 1, 2, 3 ] ] )
			+ model( 88888888888, 'later', 'Null' )
			+ model( 25, 'root', 'Null', [ [ 'Lcl Translation', 'Lcl Translation', 1, 2, 3 ], [ 'Lcl Rotation', 'Lcl Rotation', 10, 20, 30 ], [ 'Lcl Scaling', 'Lcl Scaling', 1, 2, 3 ], [ 'RotationOrder', 'enum', 2 ] ] )
			+ [ 0, 1, 2 ].map( ( inherit ) => model( 20 + inherit, `inherit ${ inherit }`, 'Mesh', [
				[ 'InheritType', 'enum', inherit ],
				[ 'RotationOrder', 'enum', inherit * 3 ],
				[ 'RotationOffset', 'Vector3D', 0.1, 0.2, 0.3 ],
				[ 'RotationPivot', 'Vector3D', 1, 0.5, - 0.5 ],
				[ 'ScalingOffset', 'Vector3D', - 0.1, 0, 0.4 ],
				[ 'ScalingPivot', 'Vector3D', 0.5, 0.25, 0 ],
				[ 'PreRotation', 'Vector3D', - 90, 0, 15 ],
				[ 'PostRotation', 'Vector3D', 5, 10, 0 ],
				[ 'Lcl Translation', 'Lcl Translation', inherit, 1, - 2 ],
				[ 'Lcl Rotation', 'Lcl Rotation', 40, 50, 60 ],
				[ 'Lcl Scaling', 'Lcl Scaling', 2, 1, 0.5 ],
				[ 'GeometricTranslation', 'Vector3D', 0, 0, 1 ],
				[ 'GeometricRotation', 'Vector3D', 0, 45, 0 ],
				[ 'GeometricScaling', 'Vector3D', 1, 3, 1 ],
			] ) ).join( '' ),
		connections: [ [ 99999999999, 0 ], [ 88888888888, 0 ], [ 25, 0 ], [ 20, 25 ], [ 21, 25 ], [ 22, 25 ], [ 10, 20 ], [ 10, 21 ], [ 10, 22 ] ],
	} ),

	single_group: file( {
		settings: '		P: "UpAxis", "int", "Integer", "",1\n		P: "UnitScaleFactor", "double", "Number", "",1\n		P: "AmbientColor", "ColorRGB", "Color", "",0,0,0\n',
		objects: geometry( 10, [ '0', '0', '0', '1', '0,\n0', '0', '1,\n0' ], [ 0, 1, - 3, 0, 9, - 3, 0, - 2 ] )
			+ model( 20, 'only', 'Null' ) + model( 21, 'child', 'Mesh' ),
		connections: [ [ 20, 0 ], [ 21, 20 ], [ 10, 21 ] ],
	} ).replaceAll( '\n', '\r\n' ),

};

const parse = ( bytes ) => describe( new FBXLoader().parse( bytes, '' ) );
const buffer = ( text ) => new TextEncoder().encode( text ).buffer;

const bunny = fs.readFileSync( path.join( THREE, 'examples/models/fbx/stanford-bunny.fbx' ) );
const oracle = {
	bunny: parse( bunny.buffer.slice( bunny.byteOffset, bunny.byteOffset + bunny.byteLength ) ),
	synthetic: Object.fromEntries( Object.entries( synthetic ).map( ( [ name, text ] ) => [ name, { text, scene: parse( buffer( text ) ) } ] ) ),
};

fs.writeFileSync( new URL( './oracle.json', import.meta.url ), JSON.stringify( oracle, null, '\t' ) + '\n' );
