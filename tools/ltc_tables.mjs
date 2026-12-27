// The two LTC lookup tables of
// `examples/jsm/lights/RectAreaLightTexturesLib.js`, as the little-endian
// `Float32Array`s three uploads, for `src/addons/rect_area_light_ltc_{1,2}.bin`.
//
//     THREE_JS_DIR=… node tools/ltc_tables.mjs
//
// `cargo test --test rect_area_light` checks the two files against the
// checkout, so run this again when it says they differ.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { register } from 'node:module';

const threeDir = process.env.THREE_JS_DIR;
if ( ! threeDir ) throw new Error( 'set THREE_JS_DIR to the pinned three.js checkout' );

// The addon imports the bare specifier 'three'.
const three = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
register( 'data:text/javascript,' + encodeURIComponent( `
export function resolve( specifier, context, next ) {
	return specifier === 'three' ? { url: ${ JSON.stringify( three ) }, shortCircuit: true } : next( specifier, context );
}` ) );

const { RectAreaLightTexturesLib } = await import( pathToFileURL( path.join( threeDir, 'examples/jsm/lights/RectAreaLightTexturesLib.js' ) ).href );
RectAreaLightTexturesLib.init();

const out = path.join( path.dirname( fileURLToPath( import.meta.url ) ), '../src/addons' );
for ( const [ name, texture ] of [ [ '1', RectAreaLightTexturesLib.LTC_FLOAT_1 ], [ '2', RectAreaLightTexturesLib.LTC_FLOAT_2 ] ] ) {

	const { data, width, height } = texture.image;
	if ( data.length !== width * height * 4 || width !== 64 || height !== 64 ) throw new Error( `LTC table ${ name } is not 64x64 RGBA` );
	const bytes = Buffer.alloc( data.length * 4 );
	data.forEach( ( v, i ) => bytes.writeFloatLE( v, i * 4 ) );
	fs.writeFileSync( path.join( out, `rect_area_light_ltc_${ name }.bin` ), bytes );

}
