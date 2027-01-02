import { number } from '../describe.mjs';

const TYPES = [ 'MeshBasicMaterial', 'MeshPhongMaterial', 'MeshLambertMaterial', 'MeshToonMaterial', 'MeshMatcapMaterial',
	'MeshStandardMaterial', 'MeshPhysicalMaterial', 'MeshNormalMaterial', 'LineBasicMaterial', 'LineDashedMaterial',
	'PointsMaterial', 'SpriteMaterial', 'ShadowMaterial' ];

// What the port holds; `tests/loaders_exchange/material.rs` reads the same.
const COLORS = [ 'color', 'sheenColor', 'emissive', 'specular', 'specularColor', 'attenuationColor' ];
const NUMBERS = [ 'roughness', 'metalness', 'sheen', 'sheenRoughness', 'retroreflectivity', 'dispersion', 'specularIntensity',
	'shininess', 'clearcoat', 'clearcoatRoughness', 'diffuseRoughness', 'iridescence', 'iridescenceIOR',
	'iridescenceThicknessMinimum', 'iridescenceThicknessMaximum', 'transmission', 'thickness', 'attenuationDistance',
	'anisotropy', 'anisotropyRotation', 'ior', 'opacity', 'alphaTest', 'rotation', 'size', 'bumpScale', 'displacementScale',
	'displacementBias', 'emissiveIntensity', 'refractionRatio', 'lightMapIntensity', 'aoMapIntensity',
	'polygonOffsetFactor', 'polygonOffsetUnits', 'linewidth', 'scale', 'dashSize', 'gapSize' ];
const BOOLEANS = [ 'fog', 'flatShading', 'transparent', 'alphaHash', 'depthTest', 'depthWrite', 'colorWrite', 'stencilWrite',
	'wireframe', 'alphaToCoverage', 'premultipliedAlpha', 'forceSinglePass', 'visible', 'sizeAttenuation', 'vertexColors',
	'polygonOffset' ];
const MAPS = [ 'map', 'matcap', 'alphaMap', 'bumpMap', 'normalMap', 'displacementMap', 'roughnessMap', 'metalnessMap',
	'emissiveMap', 'specularMap', 'specularColorMap', 'lightMap', 'aoMap', 'gradientMap', 'clearcoatMap', 'clearcoatRoughnessMap',
	'clearcoatNormalMap', 'iridescenceThicknessMap', 'transmissionMap', 'thicknessMap', 'anisotropyMap' ];
const VECTORS = [ 'normalScale', 'clearcoatNormalScale' ];
const CONSTANTS = { blending: 2, side: 2, depthFunc: 4, blendSrc: 208, blendDst: 209, blendEquation: 103, blendSrcAlpha: 201,
	blendDstAlpha: 200, blendEquationAlpha: 104, stencilFunc: 514, stencilFail: 7681, stencilZFail: 34055, stencilZPass: 5386,
	stencilWriteMask: 15, stencilRef: 3, stencilFuncMask: 7 };

export const cases = ( { three } ) => {

	const texture = new three.Texture();
	texture.uuid = 'texture';

	const parse = ( text ) => {

		const m = new three.MaterialLoader().setTextures( { texture } ).parse( JSON.parse( text ) );
		const out = {};
		const read = ( keys, value ) => keys.filter( ( key ) => m[ key ] !== undefined ).forEach( ( key ) => out[ key ] = value( m[ key ] ) );
		read( COLORS, ( c ) => c.getHex() );
		read( NUMBERS, number );
		read( BOOLEANS, ( b ) => b );
		read( MAPS, ( map ) => map !== null );
		read( VECTORS, ( v ) => v.toArray() );
		read( Object.keys( CONSTANTS ), ( c ) => c );
		// The physical one is its ior.
		if ( m.type !== 'MeshPhysicalMaterial' ) read( [ 'reflectivity' ], number );
		return out;

	};

	const json = ( name, value ) => ( { name, input: JSON.stringify( value ), parse } );
	// Everything the class has, changed, as `toJSON()` writes it.
	const changed = ( type ) => {

		const m = new three[ type ]();
		const has = ( keys ) => keys.filter( ( key ) => m[ key ] !== undefined );
		has( COLORS ).forEach( ( key, i ) => m[ key ].setHex( 0x102030 * ( i + 1 ) ) );
		has( NUMBERS ).forEach( ( key, i ) => m[ key ] = ( i + 1 ) / 64 );
		has( BOOLEANS ).forEach( ( key ) => m[ key ] = ! m[ key ] );
		has( MAPS ).forEach( ( key ) => m[ key ] = texture );
		has( VECTORS ).forEach( ( key ) => m[ key ].set( 0.5, - 0.25 ) );
		has( Object.keys( CONSTANTS ) ).forEach( ( key ) => m[ key ] = CONSTANTS[ key ] );
		if ( m.ior !== undefined ) m.ior = 1.75;
		else if ( m.reflectivity !== undefined ) m.reflectivity = 0.5;
		const { textures, images, ...out } = m.toJSON();
		return out;

	};

	return [
		...TYPES.map( ( type ) => json( `${ type }_by_type_only`, { type } ) ),
		...TYPES.map( ( type ) => json( `${ type }_to_json`, new three[ type ]().toJSON() ) ),
		...TYPES.map( ( type ) => json( `${ type }_changed`, changed( type ) ) ),
		json( 'scalar_normal_scale', { type: 'MeshStandardMaterial', normalScale: 2 } ),
		json( 'numbered_vertex_colors', { type: 'MeshBasicMaterial', vertexColors: 2 } ),
		json( 'no_vertex_colors', { type: 'MeshBasicMaterial', vertexColors: 0 } ),
		json( 'iridescence_range', { type: 'MeshPhysicalMaterial', iridescenceThicknessRange: [ 50, 250 ] } ),
		json( 'infinite_attenuation', { type: 'MeshPhysicalMaterial', attenuationDistance: null } ),
		json( 'missing_texture', { type: 'MeshBasicMaterial', map: 'another' } ),
		json( 'settings_of_another_class', { type: 'MeshNormalMaterial', color: 0xff0000, emissive: 0xff00 } ),
	];

};
