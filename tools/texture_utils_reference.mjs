// Run three.js' TextureUtils over every format, type and fit the port checks.
// Fractions are strings: serde_json's default parser can miss the last bit.
// Usage: node tools/texture_utils_reference.mjs <three.js dir>
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const load = file => import( pathToFileURL( path.resolve( process.argv[ 2 ], file ) ) );
const constants = await load( 'src/constants.js' );
const { Texture } = await load( 'src/textures/Texture.js' );
const { TextureUtils } = await load( 'src/extras/TextureUtils.js' );

const named = suffix => Object.entries( constants )
	.filter( ( [ name, value ] ) => name.endsWith( suffix ) && Number.isInteger( value ) && value >= 1009 )
	.map( ( [ , value ] ) => value );

const lengths = [];
for ( const [ width, height ] of [[ 1, 1 ], [ 3, 5 ], [ 13, 7 ], [ 16, 16 ], [ 121, 61 ], [ 40000, 40000 ]] ) {

	for ( const format of named( 'Format' ) ) {

		for ( const type of named( 'Type' ) ) {

			let bytes = null;
			try {

				bytes = String( TextureUtils.getByteLength( width, height, format, type ) );

			} catch { /* three.js throws: null */ }

			lengths.push( [ width, height, format, type, bytes ] );

		}

	}

}

const fits = [];
for ( const [ width, height ] of [[ 0, 0 ], [ 1, 1 ], [ 300, 100 ], [ 100, 300 ], [ 1920, 1080 ]] ) {

	for ( const aspect of [ 0.3, 1, 1.5, 16 / 9, 3, 7.7 ] ) {

		for ( const name of [ 'contain', 'cover', 'fill' ] ) {

			const texture = new Texture( { width, height } );
			texture.repeat.set( 5, 6 );
			texture.offset.set( 7, 8 );
			TextureUtils[ name ]( texture, aspect );
			texture.updateMatrix();
			fits.push( [ width, height, String( aspect ), name, [ ...texture.repeat, ...texture.offset, ...texture.matrix.elements ].map( String ) ] );

		}

	}

}

console.log( JSON.stringify( { formats: named( 'Format' ), types: named( 'Type' ), lengths, fits } ) );
