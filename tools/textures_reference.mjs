// The constructor defaults of three.js' texture classes, what `clone()` keeps,
// and the WGSL `WGSLNodeBuilder` writes for a layer of an array texture.
// Usage: node tools/textures_reference.mjs <three.js dir>
import path from 'node:path';
import { pathToFileURL } from 'node:url';

// `GPUTexture` flags the renderer modules read at load time.
globalThis.self = globalThis;
globalThis.GPUShaderStage ??= { VERTEX: 1, FRAGMENT: 2, COMPUTE: 4 };

const load = file => import( pathToFileURL( path.resolve( process.argv[ 2 ], file ) ) );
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
} ) );
