import zlib from 'node:zlib';
import { array, number, numbers } from '../describe.mjs';

export const binary = true;

const VOXELS = 24;
const raw = ( Type, f = ( i ) => i * 7 - 20 ) => Buffer.from( Type.from( { length: VOXELS }, ( _, i ) => f( i ) ).buffer );

function nrrd( fields, data = '' ) {

	const defaults = { type: 'short', dimension: '3', sizes: '4 3 2', encoding: 'raw' };
	// The loader drops the header's last character.
	const last = { 'space origin': '(0,0,0)' };
	const merged = Object.entries( { ...defaults, ...fields, ...last } ).filter( ( [ , v ] ) => v !== null );
	const header = [ 'NRRD0004', '# a comment: skipped', ...merged.map( ( [ k, v ] ) => `${ k }: ${ v }` ) ].join( '\n' );
	return Buffer.concat( [ Buffer.from( header + '\n\n', 'latin1' ), Buffer.from( data ) ] );

}

export const cases = async ( { addon } ) => {

	const { NRRDLoader } = await addon( 'loaders/NRRDLoader.js' );
	const parse = ( data, { segmentation = false } ) => {

		const loader = new NRRDLoader();
		loader.setSegmentation( segmentation );
		const v = loader.parse( data );
		const planes = {};
		for ( const [ i, axis ] of [ 'x', 'y', 'z' ].entries() ) {

			for ( const at of [ 0, Math.floor( v.RASDimensions[ i ] / 2 ) ] ) {

				let plane;
				try {

					plane = v.extractPerpendicularPlane( axis, at );
					const { iLength: w, jLength: h, sliceAccess } = plane;
					planes[ `${ axis } ${ at }` ] = {
						lengths: [ w, h ],
						size: numbers( [ plane.planeWidth, plane.planeHeight ] ),
						matrix: numbers( plane.matrix.elements ),
						access: [ [ 0, 0 ], [ w - 1, 0 ], [ 0, h - 1 ], [ w >> 1, h >> 1 ] ].map( ( [ i, j ] ) => sliceAccess( i, j ) ),
					};

				} catch {

					planes[ `${ axis } ${ at }` ] = null;

				}

			}

		}

		return {
			type: v.data.constructor.name,
			data: array( v.data ),
			dimensions: v.dimensions,
			axisOrder: v.axisOrder.join( '' ),
			spacing: numbers( v.spacing ),
			matrix: numbers( v.matrix.elements ),
			inverseMatrix: numbers( v.inverseMatrix.elements ),
			RASDimensions: numbers( v.RASDimensions ),
			window: numbers( [ v.windowLow, v.windowHigh, v.lowerThreshold, v.upperThreshold ] ),
			segmentation: v.segmentation,
			header: {
				type: v.header.type,
				sizes: numbers( v.header.sizes ),
				vectors: v.header.vectors.map( numbers ),
				space: v.header.space ?? null,
				origin: v.header.space_origin ?? null,
				dim: number( v.header.dim ),
			},
			planes,
			reverseAccess: v.reverseAccess( 17 ),
		};

	};

	const file = ( name, fields, data, options ) => ( { name, input: nrrd( fields, data ), options, parse } );
	const text = Array.from( { length: VOXELS }, ( _, i ) => i % 5 ? `${ i * 3 - 9 }.5` : `${ i }e1` ).join( ' \n\t' );
	const types = {
		uint8: Uint8Array, 'signed char': Int8Array, ushort: Uint16Array, int16_t: Int16Array,
		'unsigned int': Uint32Array, int: Int32Array, float: Float32Array, double: Float64Array,
	};
	const typed = Object.entries( types );

	return [
		{ name: 'I', asset: 'models/nrrd/I.nrrd', parse },
		{ name: 'stent', asset: 'models/nrrd/stent.nrrd', parse },
		...typed.map( ( [ type, Type ] ) => file( `raw ${ type }`, { type }, raw( Type ) ) ),
		...typed.map( ( [ type ] ) => file( `ascii ${ type }`, { type, encoding: 'ascii' }, text ) ),
		file( 'hex', { type: 'uchar', encoding: 'hex' }, 'ff 0x10 1FF zz -1 g ' ),
		file( 'text longer than the sizes', { encoding: 'txt', sizes: '1 1 2' }, '1 2 3 4' ),
		file( 'gzip', { encoding: 'gz' }, zlib.gzipSync( raw( Int16Array ) ) ),
		file( 'nan voxels', { type: 'float' }, raw( Float32Array, ( i ) => i % 3 ? i : NaN ) ),
		file( 'spacings', { spacings: '0.5 nan 2' }, raw( Int16Array ) ),
		file( 'swapped axes', { 'space directions': '(0,2,0) (0,0,-1.5) (0.5,0,0)', space: 'left-anterior-superior' }, raw( Int16Array ) ),
		file( 'swapped axes, segmentation', { 'space directions': '(0,2,0) (0,0,-1.5) (0.5,0,0)' }, raw( Int16Array ), { segmentation: true } ),
		file( 'posterior', { 'space directions': '(-1,0,0) (0,1.25,0) (0,0,3)', space: 'left-posterior-superior' }, raw( Int16Array ) ),
		file( 'oblique', { 'space directions': '(1,1,0) (-1,1,0) (0,0,1)' }, raw( Int16Array ) ),
		file( 'four sizes', { sizes: '4 3 1 2' }, raw( Int16Array ) ),
		file( 'crlf', { sizes: '4 3 2\r', kinds: 'a b c\r' }, raw( Int16Array ) ),
		file( 'data shorter than the sizes', {}, raw( Int16Array ).subarray( 0, 10 ) ),
		file( 'odd byte count', {}, raw( Int16Array ).subarray( 1 ) ),
		file( 'bzip2', { encoding: 'bzip2' }, 'x' ),
		file( 'damaged gzip', { encoding: 'gzip' }, zlib.gzipSync( raw( Int16Array ) ).subarray( 3 ) ),
		file( 'unknown type', { type: 'block' }, raw( Int16Array ) ),
		file( 'no sizes', { sizes: null, encoding: 'ascii' }, '1' ),
		file( 'no encoding', { encoding: null }, raw( Int16Array ) ),
		file( 'two space directions', { 'space directions': '(1,0,0) (0,1,0)' }, raw( Int16Array ) ),
		file( 'space directions without vectors', { 'space directions': 'none' }, raw( Int16Array ) ),
		{ name: 'last character dropped', input: 'NRRD0004\nencoding: ascii\nsizes: 1 1 1\ntype: shortx\n\n5', parse },
		{ name: 'directions lose their last bracket', input: 'NRRD0004\ntype: short\nencoding: ascii\nsizes: 1 1 1\nspace directions: (1,0,0) (0,1,0) (0,0,1)\n\n5', parse },
		{ name: 'not nrrd', input: 'NRRD\ntype: short\nencoding: ascii\nsizes: 1 1 1\n\n', parse },
		{ name: 'no blank line', input: 'NRRD0004\ntype: short\n', parse },
	];

};
