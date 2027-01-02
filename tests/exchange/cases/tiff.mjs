import { array } from '../describe.mjs';

export const binary = true;

// UTIF looks for a colour library on `window`, and logs.
globalThis.window ??= {};
function quietly( f ) {

	const { log } = console;
	console.log = () => {};
	try {

		return f();

	} finally {

		console.log = log;

	}

}

const describe = ( { width, height, data } ) => ( { width, height, data: array( data ) } );

// As `files/make_tiff.py` writes them, mostly with libtiff.
const FILES = [
	'bilevel', 'deflate_rgb16', 'deflate_rgb16_be', 'fax2', 'fax3', 'fax3_2d', 'fax4', 'fax4_lsb',
	'float_rgb', 'grey16', 'grey8', 'logluv', 'lzw', 'lzw_predictor', 'packbits_palette', 'thunder',
	'tiles_rgba', 'ycbcr_422',
];

export const cases = async ( { addon, file } ) => {

	const { TIFFLoader } = await addon( 'loaders/TIFFLoader.js' );
	const parse = ( bytes ) => quietly( () => describe( new TIFFLoader().parse( bytes ) ) );

	return [
		...[ 'crate_lzw', 'crate_uncompressed' ].map( ( name ) => ( { name, asset: `textures/tiff/${ name }.tif`, parse } ) ),
		...FILES.map( ( name ) => ( { name, file: `tiff/${ name }.tif`, parse } ) ),
		{ name: 'cmyk', file: 'tiff/cmyk.tif', parse: ( bytes ) => quietly( () => {

			const image = new TIFFLoader().parse( bytes );
			// UTIF works out the last alpha from a sample past the end.
			image.data[ image.data.length - 1 ] = 255;
			return describe( image );

		} ) },
		// Valid files UTIF misreads, as Pillow reads them.
		...JSON.parse( file( 'tiff/pillow.json' ) ).map( ( { file, data, ...size } ) => ( {
			name: file, file: `tiff/${ file }`, parse: () => describe( { ...size, data: Buffer.from( data, 'hex' ) } ),
		} ) ),
	];

};
