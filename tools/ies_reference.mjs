// What `tests/loaders_ies.rs` compares the port with, as JSON on stdout: the
// textures three's own `IESLoader.parse()` makes of the files named, one per
// file and texture type.
//
//     node tools/ies_reference.mjs <three.js checkout> <file.ies>...
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { register } from 'node:module';

const [ , , checkout, ...files ] = process.argv;
const url = ( file ) => pathToFileURL( path.join( checkout, file ) ).href;

// The addons import the bare specifier 'three'.
const three = url( 'build/three.module.js' );
register( 'data:text/javascript,' + encodeURIComponent( `
export function resolve( specifier, context, next ) {
	return specifier === 'three' ? { url: ${ JSON.stringify( three ) }, shortCircuit: true } : next( specifier, context );
}` ) );

const THREE = await import( three );
const { IESLoader } = await import( url( 'examples/jsm/loaders/IESLoader.js' ) );

const types = { half: THREE.HalfFloatType, float: THREE.FloatType, byte: THREE.UnsignedByteType };
const out = files.map( ( file ) => {

	const text = fs.readFileSync( file, 'utf8' );
	const textures = {};
	for ( const [ name, type ] of Object.entries( types ) ) {

		const loader = new IESLoader();
		loader.type = type;
		const texture = loader.parse( text );
		const { data, width, height } = texture.image;
		textures[ name ] = {
			width, height,
			linear: texture.minFilter === THREE.LinearFilter && texture.magFilter === THREE.LinearFilter,
			clampS: texture.wrapS === THREE.ClampToEdgeWrapping,
			repeatT: texture.wrapT === THREE.RepeatWrapping,
			red: texture.format === THREE.RedFormat,
			bytes: Buffer.from( data.buffer, data.byteOffset, data.byteLength ).toString( 'hex' )
		};

	}

	return textures;

} );

process.stdout.write( JSON.stringify( out ) );
