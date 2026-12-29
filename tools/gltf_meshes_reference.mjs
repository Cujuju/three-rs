// Runs three.js' own `GLTFLoader` under node on a glTF read from stdin and
// prints its track names and `gltf.scene` as nested JSON: every node's name, type, `userData`,
// position, geometry, material, morph state, skeleton and instances.
// `tests/gltf_meshes.rs` builds the same JSON from the port and compares.
//
//   node tools/gltf_meshes_reference.mjs <three.js checkout> < asset.glb
//
// Geometries and textures carry an `id`, numbered as first met, so the
// comparison covers which objects share one.
//
// Node has no image decoder: an image with a `fails` extra is rejected, and
// any other becomes an empty `Texture`.

import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { pathToFileURL } from 'node:url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: gltf_meshes_reference.mjs <three.js checkout> < asset.glb' );
	process.exit( 2 );

}

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The loader imports from the bare specifier `'three'`, which node cannot
// resolve out of a checkout, so it is copied out with the import rewritten.
const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-gltf-meshes-' ) );
for ( const file of [ 'loaders/GLTFLoader.js', 'utils/BufferGeometryUtils.js', 'utils/SkeletonUtils.js' ] ) {

	const extra = file === 'loaders/GLTFLoader.js' ? '\nexport { GLTFParser };\n' : '';
	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm', file ), 'utf8' )
		.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( file ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, file ), source + extra );

}

const { GLTFLoader, GLTFParser } = await import( pathToFileURL( path.join( temporary, 'loaders/GLTFLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

GLTFParser.prototype.loadImageSource = function ( index ) {

	if ( this.sourceCache[ index ] !== undefined ) return this.sourceCache[ index ].then( texture => texture.clone() );

	const { extras } = this.json.images[ index ];
	this.sourceCache[ index ] = extras && extras.fails ? Promise.reject( new Error( 'image' ) ) : Promise.resolve( new THREE.Texture() );
	return this.sourceCache[ index ];

};

const bytes = fs.readFileSync( 0 );
const input = bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength );
const gltf = await new GLTFLoader().parseAsync( input, '' );

const geometryIds = new Map();
const textureIds = new Map();

function idOf( ids, object ) {

	if ( ! ids.has( object ) ) ids.set( object, ids.size );
	return ids.get( object );

}

function attribute( a ) {

	const array = [];
	for ( let i = 0; i < a.count; i ++ ) {

		for ( let c = 0; c < a.itemSize; c ++ ) array.push( a.getComponent( i, c ) );

	}

	return { item_size: a.itemSize, instanced: a.isInstancedBufferAttribute === true, array };

}

function geometry( g ) {

	const attributes = {};
	for ( const name in g.attributes ) attributes[ name ] = attribute( g.attributes[ name ] );

	const morph = {};
	for ( const name in g.morphAttributes ) morph[ name ] = g.morphAttributes[ name ].map( attribute );

	return {
		id: idOf( geometryIds, g ),
		attributes,
		index: g.index ? Array.from( g.index.array ) : null,
		morph,
		morph_relative: g.morphTargetsRelative,
	};

}

const FILTERS = {
	[ THREE.NearestFilter ]: 'Nearest',
	[ THREE.NearestMipmapNearestFilter ]: 'NearestMipmapNearest',
	[ THREE.NearestMipmapLinearFilter ]: 'NearestMipmapLinear',
	[ THREE.LinearFilter ]: 'Linear',
	[ THREE.LinearMipmapNearestFilter ]: 'LinearMipmapNearest',
	[ THREE.LinearMipmapLinearFilter ]: 'LinearMipmapLinear',
};
const WRAPPINGS = {
	[ THREE.ClampToEdgeWrapping ]: 'ClampToEdge',
	[ THREE.RepeatWrapping ]: 'Repeat',
	[ THREE.MirroredRepeatWrapping ]: 'MirroredRepeat',
};

function texture( t ) {

	return t ? {
		id: idOf( textureIds, t ),
		wrap: [ WRAPPINGS[ t.wrapS ], WRAPPINGS[ t.wrapT ] ],
		mag: FILTERS[ t.magFilter ],
		min: FILTERS[ t.minFilter ],
		mipmaps: t.generateMipmaps,
		channel: t.channel,
		repeat: t.repeat.toArray(),
		srgb: t.colorSpace === THREE.SRGBColorSpace,
	} : null;

}

function material( m ) {

	const out = {
		type: m.type,
		color: m.color.toArray(),
		opacity: m.opacity,
		transparent: m.transparent,
		alpha_test: m.alphaTest,
		depth_write: m.depthWrite,
		double_sided: m.side === THREE.DoubleSide,
		vertex_colors: m.vertexColors,
		map: texture( m.map ),
	};
	if ( m.isPointsMaterial ) out.size_attenuation = m.sizeAttenuation;
	if ( m.isMeshStandardMaterial ) {

		out.flat_shading = m.flatShading;
		out.metalness = m.metalness;
		out.roughness = m.roughness;
		out.normal_scale = m.normalScale.toArray();
		out.bump_scale = m.bumpScale;
		out.bump_map = texture( m.bumpMap );

	}
	if ( m.isMeshPhysicalMaterial ) {

		out.dispersion = m.dispersion;
		out.sheen_color_map = texture( m.sheenColorMap );
		out.sheen_roughness_map = texture( m.sheenRoughnessMap );
		out.specular_intensity_map = texture( m.specularIntensityMap );
		out.diffuse_roughness_map = texture( m.diffuseRoughnessMap );
		out.iridescence_map = texture( m.iridescenceMap );
		out.iridescence_thickness_map = texture( m.iridescenceThicknessMap );

	}

	return out;

}

function node( o ) {

	const out = {
		name: o.name,
		type: o.type,
		user_data: o.userData,
		position: o.position.toArray(),
		children: o.children.map( node ),
	};
	if ( o.geometry ) {

		out.geometry = geometry( o.geometry );
		out.material = material( o.material );

	}

	if ( o.geometry ) {

		out.influences = o.morphTargetInfluences || [];
		out.dictionary = o.morphTargetDictionary || {};

	}

	if ( o.isSkinnedMesh ) {

		out.bones = o.skeleton ? o.skeleton.bones.map( b => b.name ) : null;

	}

	if ( o.isInstancedMesh ) {

		out.instances = {
			count: o.count,
			matrices: Array.from( o.instanceMatrix.array ),
			color: o.instanceColor ? attribute( o.instanceColor ).array : null,
		};

	}

	return out;

}

const tracks = gltf.animations.flatMap( clip => clip.tracks.map( track => track.name ) );
console.log( JSON.stringify( { scene: node( gltf.scene ), tracks } ) );
