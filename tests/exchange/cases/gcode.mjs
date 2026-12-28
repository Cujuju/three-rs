import { object } from '../describe.mjs';

const LAYERS = `; a comment line
G28 ; home
G92 E0
G1 Z0.2 F3000
G1 X10 Y5 E1 ; extrude
g1 x20 y5 e2.5
G1 X20 Y15
G2 X30 Y15 I5 E3
G1 Z0.4
G1 X10 Y15 E4
G1 X0 Y0 E3.5
G1 X5 E4
G92 X100 E0
G1 X90 E1
`;

export const cases = async ( { addon } ) => {

	const { GCodeLoader } = await addon( 'loaders/GCodeLoader.js' );
	const parse = ( text, options ) => object( Object.assign( new GCodeLoader(), options ).parse( text ) );

	const splitLayer = { splitLayer: true };
	return [
		{ name: 'benchy', asset: 'models/gcode/benchy.gcode', parse },
		{ name: 'benchy_split', asset: 'models/gcode/benchy.gcode', options: splitLayer, parse },
		{ name: 'm82', asset: 'models/gcode/test_m82.gcode', parse },
		{ name: 'm83', asset: 'models/gcode/test_m83.gcode', options: splitLayer, parse },
		{ name: 'layers', input: LAYERS, parse },
		{ name: 'layers_split', input: LAYERS, options: splitLayer, parse },
		{ name: 'crlf', input: LAYERS.replaceAll( '\n', '\r\n' ), options: splitLayer, parse },
		{ name: 'relative', input: 'G91\nG1 Z1\nG1 X1 E1\nG1 X1 Y1 E1\nG1 Z1 E-1\nG1 X-1 E.5\nG90\nG1 X0 E9', options: splitLayer, parse },
		{ name: 'relative_with_absolute_extruder', input: 'G91\nM82\nG1 X1 E1\nG1 X1 E2\nG1 X1 E-2\nM83\nG1 X1 E1', options: splitLayer, parse },
		{ name: 'absolute_with_relative_extruder', input: 'M83\nG1 X1 E1\nG1 X2 E1\nG1 X3\nG1 X4 E-1\nG1 Z3 E1\nG90\nG1 X9 E1', options: splitLayer, parse },
		{ name: 'odd_arguments', input: 'G1  X1   Y\nG1 X E1\nG1 X2 X3 E2\nG1 X1e1 Yabc\nG1X5 E9\nG1 X7;\nG1 X8;;E50 E60', options: splitLayer, parse },
		{ name: 'empty', input: '', parse },
		{ name: 'empty_split', input: '', options: splitLayer, parse },
	];

};
