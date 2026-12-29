// The constructor defaults of three.js' texture classes, what `clone()` keeps,
// and the WGSL `WGSLNodeBuilder` writes for a layer of an array texture.
// Usage: node tools/textures_reference.mjs <three.js dir>
import path from 'node:path';
import { pathToFileURL } from 'node:url';

// `GPUTexture` flags the renderer modules read at load time.
globalThis.self = globalThis;
globalThis.GPUShaderStage ??= { VERTEX: 1, FRAGMENT: 2, COMPUTE: 4 };

const load = file => import( pathToFileURL( path.resolve( process.argv[ 2 ], file ) ) );
const { getTextureType } = await load( 'src/nodes/core/NodeUtils.js' );
const { Texture } = await load( 'src/textures/Texture.js' );
const constants = await load( 'src/constants.js' );
const { CanvasTexture } = await load( 'src/textures/CanvasTexture.js' );
const { DataArrayTexture } = await load( 'src/textures/DataArrayTexture.js' );
const { FramebufferTexture } = await load( 'src/textures/FramebufferTexture.js' );
const { ExternalTexture } = await load( 'src/textures/ExternalTexture.js' );
const { default: WGSLNodeBuilder } = await load( 'src/renderers/webgpu/nodes/WGSLNodeBuilder.js' );

const name = ( value, suffix ) => Object.keys( constants )
	.find( key => key.endsWith( suffix ) && constants[ key ] === value );
const describe = texture => ( {
	size: [ texture.image?.width ?? 0, texture.image?.height ?? 0 ],
	wrapS: name( texture.wrapS, 'Wrapping' ),
	wrapT: name( texture.wrapT, 'Wrapping' ),
	magFilter: name( texture.magFilter, 'Filter' ),
	minFilter: name( texture.minFilter, 'Filter' ),
	anisotropy: texture.anisotropy,
	format: name( texture.format, 'Format' ),
	type: name( texture.type, 'Type' ),
	colorSpace: texture.colorSpace,
	generateMipmaps: texture.generateMipmaps,
	flipY: texture.flipY,
	premultiplyAlpha: texture.premultiplyAlpha,
	channel: texture.channel,
	matrix: texture.matrix.elements,
} );

const array = new DataArrayTexture( new Uint8Array( 4 * 2 * 3 * 4 ), 4, 2, 3 );
array.addLayerUpdate( 1 );
array.wrapS = constants.RepeatWrapping;
array.magFilter = constants.LinearFilter;
const arrayClone = array.clone();

const source = { label: 'GPUTexture' };
const external = new ExternalTexture( source );
const externalClone = external.clone();
external.sourceTexture = null;

// The two snippets that name a declaration are fixed, so the test needs none.
const builder = Object.create( WGSLNodeBuilder.prototype );
builder.isAvailable = () => true;
builder.renderer = { backend: { utils: { getTextureSampleData: () => ( { primarySamples: 1 } ) } } };
builder.generateWrapFunction = () => 'WRAP';
builder.generateTextureDimension = () => 'DIMS';
const sample = ( filter, stage ) => {

	const texture = new DataArrayTexture( null, 4, 2, 3 );
	texture.magFilter = texture.minFilter = filter;
	builder.shaderStage = stage;
	return builder.generateTexture( texture, 'MAP', 'UV', 'LAYER', null, stage );

};

// TextureNode.generate() formats the four-component fetch to getTextureType().
const tap = ( texture, filterable, format, type ) => {

	texture.format = format;
	texture.type = type;
	texture.magFilter = texture.minFilter = constants.LinearFilter;
	builder.shaderStage = 'fragment';
	builder.isAvailable = feature => feature !== 'float32Filterable' || filterable;
	const layer = texture.isDataArrayTexture ? 'LAYER' : null;
	const snippet = builder.generateTexture( texture, 'MAP', 'UV', layer, null );
	const nodeType = getTextureType( texture );
	return { nodeType, wgsl: builder.format( snippet, 'vec4', nodeType ) };

};

console.log( JSON.stringify( {
	defaults: {
		CanvasTexture: describe( new CanvasTexture( { width: 4, height: 2 } ) ),
		DataArrayTexture: describe( new DataArrayTexture( null, 4, 2, 3 ) ),
		FramebufferTexture: describe( new FramebufferTexture( 4, 2 ) ),
		ExternalTexture: describe( new ExternalTexture( source ) ),
	},
	arrayClone: { ...describe( arrayClone ), layerUpdates: arrayClone.layerUpdates.size },
	externalCloneKeepsSource: externalClone.sourceTexture === source,
	wgsl: {
		nearest: sample( constants.NearestFilter, 'fragment' ),
		linear: sample( constants.LinearFilter, 'fragment' ),
	},
	taps: {
		float: tap( new Texture(), false, constants.RedFormat, constants.FloatType ),
		floatLinear: tap( new Texture(), true, constants.RedFormat, constants.FloatType ),
		array: tap( new DataArrayTexture(), false, constants.RGFormat, constants.FloatType ),
		arrayLinear: tap( new DataArrayTexture(), true, constants.RGFormat, constants.FloatType ),
		rgb9e5: tap( new Texture(), false, constants.RGBFormat, constants.UnsignedInt5999Type ),
		rg11b10: tap( new Texture(), false, constants.RGBFormat, constants.UnsignedInt101111Type ),
	},
} ) );
