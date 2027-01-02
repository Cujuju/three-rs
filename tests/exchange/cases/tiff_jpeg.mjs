import { array } from '../describe.mjs';

export const binary = true;

// UTIF looks for a colour library on `window`.
globalThis.window ??= {};

const describe = ( { width, height, data } ) => ( { width, height, data: array( data ) } );

export const cases = async ( { addon, file } ) => {

	const { TIFFLoader } = await addon( 'loaders/TIFFLoader.js' );
	const { default: UTIF } = await addon( 'libs/utif.module.js' );
	const parse = ( bytes ) => describe( new TIFFLoader().parse( bytes ) );

	return [
		{ name: 'crate_jpeg', asset: 'textures/tiff/crate_jpeg.tif', parse },
		...[ 'jpeg', 'jpeg_422_restart', 'jpeg_progressive', 'jpeg_rgb', 'old_jpeg' ]
			.map( ( name ) => ( { name, file: `tiff/${ name }.tif`, parse } ) ),
		{ name: 'jpeg_grey', file: 'tiff/jpeg_grey.tif', parse: ( bytes ) => {

			// UTIF decodes this to RGB, and then takes that for grey.
			const image = new TIFFLoader().parse( bytes );
			const decoder = new UTIF.JpegDecoder();
			decoder.parse( new Uint8Array( file( 'tiff/grey.jpg' ) ) );
			const grey = decoder.getData( image );
			image.data.forEach( ( _, i ) => image.data[ i ] = i % 4 === 3 ? 255 : grey[ i >> 2 ] );
			return describe( image );

		} },
	];

};
