import { geometry, numbers } from '../describe.mjs';

const atom = ( serial, name, xyz, element, record = 'ATOM  ' ) => record + String( serial ).padStart( 5 ) + ' '
	+ name.padEnd( 4 ) + ' MOL A   1    ' + xyz.map( ( v ) => v.toFixed( 3 ).padStart( 8 ) ).join( '' )
	+ '  1.00  0.00          ' + element.padStart( 2 );
const conect = ( ...serials ) => 'CONECT' + serials.map( ( s ) => String( s ).padStart( 5 ) ).join( '' );

const WATER = [
	'HEADER    WATER',
	atom( 1, ' O', [ 0, 0.117, - 12.5 ], 'O' ),
	atom( 2, ' H1', [ 0.757, - 0.469, 0 ], 'H' ),
	atom( 3, ' H2', [ - 0.757, - 0.469, 0 ], 'H', 'HETATM' ),
	conect( 1, 2, 3 ),
	conect( 2, 1 ),
	conect( 3, 1, 1 ),
	'END',
];

const NAMES = [ 'Al2O3', 'aspirin', 'buckyball', 'caf2', 'caffeine', 'cholesterol', 'cocaine', 'cu', 'cubane',
	'diamond', 'ethanol', 'glucose', 'graphite', 'lsd', 'lycopene', 'nacl', 'nicotine', 'ybco' ];

export const cases = async ( { addon } ) => {

	const { PDBLoader } = await addon( 'loaders/PDBLoader.js' );
	const parse = ( text ) => {

		const { geometryAtoms, geometryBonds, json } = new PDBLoader().parse( text );
		return {
			geometryAtoms: geometry( geometryAtoms ),
			geometryBonds: geometry( geometryBonds ),
			atoms: json.atoms.map( ( [ x, y, z, color, element ] ) => ( { position: numbers( [ x, y, z ] ), color, element } ) ),
		};

	};

	const lines = ( name, list, end = '\n' ) => ( { name, input: list.join( end ), parse } );
	return [
		...NAMES.map( ( name ) => ( { name, asset: `models/pdb/${ name }.pdb`, parse } ) ),
		lines( 'water', WATER ),
		lines( 'water_crlf', WATER, '\r\n' ),
		lines( 'element_from_the_atom_name', [ atom( 1, 'CL', [ 1, 2, 3 ], '' ), atom( 2, 'na', [ 1, 2, 3 ], '' ).trimEnd() ] ),
		lines( 'four_bonds', [ 1, 2, 3, 4, 5, 6 ].map( ( i ) => atom( i, ' C', [ i, 0, 0 ], 'C' ) ).concat( conect( 1, 2, 3, 4, 5, 6 ) ) ),
		lines( 'repeated_serial', [ atom( 1, ' C', [ 1, 0, 0 ], 'C' ), atom( 1, ' N', [ 2, 0, 0 ], 'N' ), atom( 2, ' O', [ 3, 0, 0 ], 'O' ), conect( 1, 2 ) ] ),
		lines( 'bond_before_its_atoms', [ conect( 1, 2 ), atom( 1, ' C', [ 1, 0, 0 ], 'C' ), atom( 2, ' O', [ 3, 0, 0 ], 'O' ) ] ),
		lines( 'columns_count_utf16_units', [ atom( 1, ' é', [ 1, 2, 3 ], 'C' ) ] ),
		lines( 'short_line', [ 'ATOM      1  C' ] ),
		lines( 'unknown_element', [ atom( 1, ' C', [ 1, 0, 0 ], 'Zz' ) ] ),
		lines( 'bond_to_a_missing_atom', WATER.concat( conect( 1, 9 ) ) ),
		lines( 'empty', [] ),
	];

};
