import { f32, number, numbers } from '../describe.mjs';

export const browser = true;

const ASSETS = [
	'blueprint', 'emoji', 'emptyPath', 'energy', 'hexagon', 'lineJoinsAndCaps', 'multiple-css-classes', 'singlePointTest',
	'singlePointTest2', 'singlePointTest3', 'style-css-inside-defs', 'styled-paths', 'tiger', 'zero-radius',
	...[ 1, 2, 3, 4, 5, 6, 7, 8, 9 ].map( ( n ) => `tests/${ n }` ), 'tests/ellipseTransform', 'tests/letter', 'tests/ordering',
	'tests/roundJoinPrecisionIssue', 'tests/styles', 'tests/units', 'tests/wideStroke', 'tests/closePathInitialPoint',
	'tests/closePathOpenSubpath', 'tests/currentColor', 'tests/mixed', 'tests/shortSegmentJoin', 'tests/useHref',
	'tests/zeroLengthSubpath', 'tests/zeroSizeShapes',
	...[ 'Svg-defs', 'Svg-defs2', 'Wave-defs', 'defs4', 'defs5' ].map( ( n ) => `tests/testDefs/${ n }` ),
];

const svg = ( body, attributes = '' ) => `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" ${ attributes }>${ body }</svg>`;
const d = ( data, attributes = '' ) => svg( `<path d="${ data }" ${ attributes }/>` );
const ARC = 'M0 0A5 3 20 0 1 6 2';

const SYNTHETIC = {
	// Path data.
	lines: d( 'M1 2 3 4L5 6 7 8H9 10V11 12m1 1 2 2l3 3-4-4h1 1v2 2z' ),
	curves: d( 'M0 0C1 1 2 1 3 0S5 -1 6 0Q7 1 8 0T10 0 12 1c1 1 2 1 3 0s2-1 3 0q1 1 2 0t2 0 2 1' ),
	reflect_without_control: d( 'M1 1S2 2 3 1M4 4T5 6' ),
	arcs: d( 'M0 0A5 3 20 0 1 6 2A5 3 20 1 0 0 0a1 1 0 0110 0a5 5 0 1 1 0 0A0 1 0 0 0 3 3a-2 2 0 00-1-1' ),
	arc_too_small: d( 'M0 0A1 .5 30 0 1 20 5' ),
	numbers: d( 'M.5.5-1-1+2+2 1e1 1E+1 1.e-1,5e0' ),
	close_and_go_on: d( 'M1 1L2 1 2 2zL5 5zM8 8zl1 1' ),
	close_twice: d( 'M1 1L2 1 2 2zzL5 5M8 8h1zM3 3zh1' ),
	close_and_curve: d( 'M1 1L2 1 2 2zc1 1 2 1 3 0zA5 3 20 0 1 6 2zX1' ),
	relative_close: d( 'm1 1l2 0 0 2zl1 1 0 1zh4' ),
	short_data: d( 'M0 0L1' ),
	unknown_command: d( 'M0 0L1 1X9L2 0' ),
	d_none: d( 'none' ),
	d_empty: d( '' ),
	d_missing: svg( '<path/>' ),
	no_command: d( '1 2 3' ),
	draw_before_move: d( 'L1 1' ),
	close_before_move: d( 'z' ),
	bad_number: d( 'M0 0L1..2 3' ),
	double_comma: d( 'M0 0L1,,2' ),
	bad_character: d( 'M0 0L1 2#' ),
	// Shapes.
	rect: svg( '<rect x="1" y="2" width="3" height="4"/>' ),
	rect_round: svg( '<rect x="1" y="2" rx="0.5" width="3" height="4"/><rect ry="1" rx="" width="5" height="6"/><rect rx="1" ry="2" width="9" height="9"/>' ),
	rect_too_round: svg( '<rect rx="9" width="5" height="6"/><rect ry="2" width="9" height="3"/>' ),
	no_size: svg( '<rect/><rect width="0" height="1"/><rect width="1" height="-1"/><circle/><ellipse rx="1"/><circle r="-1"/>' ),
	circle: svg( '<circle cx="1" cy="2" r="3"/><circle r="1"/>' ),
	ellipse: svg( '<ellipse cx="1" cy="2" rx="3" ry="4"/>' ),
	line: svg( '<line x1="1" y1="2" x2="3" y2="4"/><line/>' ),
	polygon: svg( '<polygon points="0,0 1,0 1e0,1.5 -.5,+2"/>' ),
	polyline: svg( '<polyline points="0 0 , 1 2\n3 4,5 6 7"/>' ),
	polyline_separators: svg( '<polyline points="0 , 0   1  ,2,3 4 ,, 5 6-7 8 .5.5 1 1e1 2"/>' ),
	polygon_no_points: svg( '<polygon/>' ),
	polygon_empty: svg( '<polygon points=""/>' ),
	// Units.
	units: svg( [ 'mm', 'cm', 'in', 'pt', 'pc', 'px', 'em', '%' ].map( ( u ) => `<circle cx="1${ u }" r="2${ u }"/>` ).join( '' ) ),
	// Transforms.
	transforms: svg( `<g transform="translate(1,2) scale(2)"><g transform="rotate(30)"><path d="${ ARC }"/><rect width="1" height="2" transform="rotate(45 1 2)"/></g></g><circle r="1"/>` ),
	transform_functions: svg( [ 'translate(3)', 'scale(2 3)', 'skewX(20)', 'skewY(-20)', 'matrix(1 2 3 4 5 6)', 'matrix(1 2)', 'rotate(10 1)', 'nope(1)', 'translate()', 'scale (2)', 'scale(-1 1)', '' ].map( ( t ) => `<path d="${ ARC } l1 1" transform="${ t }"/>` ).join( '' ) ),
	ellipse_skewed: svg( `<g transform="skewX(30) rotate(10)"><circle r="2"/><path d="${ ARC }"/><g transform="scale(1 -2)"><path d="${ ARC }"/><ellipse rx="1" ry="2"/></g></g>` ),
	ellipse_flipped: svg( `<path transform="scale(1,-1)" d="${ ARC }"/><path transform="scale(0,1)" d="${ ARC }"/>` ),
	transform_separators: svg( [ 'translate(1),scale(2)', 'translate(1) , rotate (30)', ',scale(2)', 'scale(2),', 'scale(2),,rotate(9)' ].map( ( t ) => `<path d="${ ARC }" transform="${ t }"/>` ).join( '' ) ),
	bad_transform: svg( '<circle r="1" transform="scale(1..2)"/>' ),
	// Style.
	attributes: svg( '<g fill="red" stroke="#0f0" stroke-width="3" opacity="0.5"><path d="M0 0L1 1" fill-opacity="2" stroke-opacity="-1" fill-rule="evenodd" stroke-linejoin="round" stroke-linecap="square" stroke-miterlimit="7" visibility="hidden"/><circle r="1" fill="none" opacity="0"/></g><circle r="1"/>' ),
	fills: svg( [ 'rgb(1,2,3)', 'hsl(120,50%,50%)', 'currentColor', 'nope', '#12345678', 'url(#g)', ' red', 'RED', 'rgba(9,8,7,0.5)' ].map( ( f ) => `<circle r="1" fill="${ f }"/>` ).join( '' ) ),
	inline_style: svg( '<circle r="1" fill="red" style="fill:#00f;stroke:Lime;stroke-width:2PX;opacity:50%;fill-rule:evenodd;stroke-linejoin:bevel;stroke-linecap:ROUND;stroke-miterlimit:3;stroke-opacity:.5;fill-opacity:0.25;visibility:hidden"/>' ),
	inline_invalid: svg( '<circle r="1" fill="red" style="fill:nope;stroke-width:-1;stroke-linejoin:9;opacity:x;fill-rule:odd"/>' ),
	inline_colors: svg( [ 'rgb(1 2 3)', 'rgba(1,2,3,.5)', 'hsl(120deg 100% 25%)', '#abc', '#aabbcc80', 'url(#a)', 'url( \'#b\' )', 'none', 'inherit', 'currentcolor', 'rgb(50%,0%,0%)' ].map( ( f ) => `<circle r="1" style="fill:${ f }"/>` ).join( '' ) ),
	stylesheet: svg( '<style>/* c */ .a, #b { fill: #123456; stroke-width: 4; } .b{stroke:red!important;stroke:blue;stroke-linejoin:round;stroke-linecap:round;stroke-miterlimit:9;opacity:.5} .a.c{fill:lime} @media all{.a{fill:pink}} circle{fill:teal}</style><circle class="a  b" r="1"/><circle id="b" r="1" fill="gold"/><circle class="a" id="b" style="fill:navy" r="1"/><circle class="c" r="1"/>' ),
	stylesheet_after: svg( '<circle class="a" r="1"/><style>.a{fill:red}</style><circle class="a" r="1"/>' ),
	stylesheet_in_defs: svg( '<defs><circle r="9"/><defs><style type="text/css"><![CDATA[.a{fill:red}]]></style></defs></defs><circle class="a" r="1"/>' ),
	stylesheet_not_css: svg( '<style type="text/plain">.a{fill:red}</style><circle class="a" r="1"/>' ),
	stylesheet_display: svg( '<style>.a{display:none;color:red}.b{display:block;stroke-linecap:square}</style><g class="a"><circle r="1"/></g><circle class="a b" r="1"/><circle class="b" r="2"/>' ),
	stylesheet_in_hidden: svg( '<g display="none"><style>.a{fill:red}</style></g><symbol><style>.a{stroke:lime}</style></symbol><circle class="a" r="1"/>' ),
	display: svg( '<g display="none"><circle r="1"/></g><circle r="2" style="display:none"/><circle r="3" display="nope"/><g display="inline"><circle r="4" style="display:NONE"/><circle r="5" style="display:nope"/></g><a display="none"><circle r="6"/></a>' ),
	current_color: svg( '<g color="red" fill="currentColor"><circle r="1"/><circle r="2" color="#00f" stroke=" CURRENTCOLOR "/><g style="color:#0f0;stroke:currentcolor"><circle r="3"/><path d="M0 0L1 1" color="inherit"/></g></g><circle r="4" fill="currentcolor"/>' ),
	styled_containers: svg( '<a fill="red" stroke-width="3"><circle r="1"/></a><switch stroke="lime"><circle r="2"/></switch>' ),
	stroke_scaled: svg( '<g transform="scale(2 8)"><circle r="1" stroke="red" stroke-width="3"/></g>' ),
	// Use.
	use: svg( '<defs><g id="g"><circle id="c" r="1"/></g></defs><use xlink:href="#g" x="3" y="4" fill="red"/><use xlink:href="#c" transform="scale(2)" x="1"/><use xlink:href="#nope"/><use href="#g"/>' ),
	use_nested_svg: svg( '<circle id="c" r="1"/><svg><circle id="c" r="2"/><use xlink:href="#c"/></svg><use xlink:href="#c"/>' ),
	use_symbol: svg( '<symbol id="s" fill="red"><circle r="1"/></symbol><use href="#s" x="2"/><use xlink:href="" href="#s"/><use xlink:href="#nope" href="#s"/><use/>' ),
	use_hidden: svg( '<defs><circle id="c" r="1"/><circle id="d" r="1" display="none"/></defs><use href="#c" display="none"/><use href="#d"/>' ),
	use_itself: svg( '<g id="g"><use xlink:href="#g"/></g>' ),
	// Structure.
	not_drawn: svg( [ 'defs', 'clipPath', 'mask', 'pattern', 'marker', 'symbol' ].map( ( name ) => `<${ name } id="${ name }"><circle r="1"/></${ name }>` ).join( '' ) + '<use href="#mask"/><use href="#symbol"/>' ),
	filter: svg( '<circle r="1" filter="url(#f)"/>' ),
	groups: svg( '<a><symbol><circle r="1"/></symbol></a><text>t<circle r="2"/></text><!-- <circle r="3"/> -->' ),
	prefixed: '<s:svg xmlns:s="http://www.w3.org/2000/svg"><s:circle r="1"/></s:svg>',
	no_namespace: '<svg><circle r="1" style="fill:red" fill="lime"/></svg>',
	entities: '<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://x/svg11.dtd" [<!ENTITY ns "http://www.w3.org/2000/svg"><!ENTITY red "fill:#f00">]><svg xmlns="&ns;"><circle r="1" style="&red;"/></svg>',
	// Gradients.
	gradients: svg( `<defs>
<linearGradient id="a" x1="10%" y1="0" x2="1" y2="5"><stop offset="0" stop-color="red"/><stop offset="50%" stop-color="blue"/><stop/></linearGradient>
<linearGradient id="b" xlink:href="#a" gradientUnits="userSpaceOnUse" spreadMethod="reflect" gradientTransform="rotate(30)"/>
<radialGradient id="c" href="#b" cx="3" fy="25%"><stop offset="1" style="stop-color:lime;stop-opacity:.25"/><stop offset=".5" stop-opacity="7"/></radialGradient>
<radialGradient id="d" xlink:href="#d" spreadMethod="nope"/><radialGradient id="e" gradientUnits="userSpaceOnUse"/><linearGradient/>
<linearGradient id="f" xlink:href="#h"/><linearGradient id="h" xlink:href="#f" x1="4"/>
</defs>` ),
};

// Baked gradients: compared texel by texel, with some slack, in their own
// test. The canvas may dither, which no texel here can tell from rounding.
const BAKED = {
	linear: [ '<linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="red"/><stop offset=".25" stop-color="#0f0"/><stop offset="1" stop-color="rgb(0,0,255)"/></linearGradient>', '<rect x="1" y="2" width="10" height="4" transform="rotate(20)"/>' ],
	linear_opacity: [ '<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="2" x2="8" spreadMethod="repeat"><stop offset=".2" stop-color="red" stop-opacity="1"/><stop offset=".8" stop-color="blue" stop-opacity=".5"/></linearGradient>', '<rect width="10" height="4" fill-opacity=".5" opacity=".5"/>' ],
	radial: [ '<radialGradient id="g"><stop offset="0" stop-color="white"/><stop offset="1" stop-color="black"/></radialGradient>', '<ellipse cx="4" cy="5" rx="3" ry="6" transform="skewX(10)"/>' ],
	radial_focus: [ '<radialGradient id="g" gradientUnits="userSpaceOnUse" cx="5" cy="5" r="4" fx="6" fy="3" spreadMethod="reflect" gradientTransform="translate(1 1)"><stop offset="0" stop-color="gold"/><stop offset=".5" stop-color="teal"/><stop offset="1" stop-color="navy"/></radialGradient>', '<circle cx="5" cy="5" r="5"/>' ],
	radial_focus_outside: [ '<radialGradient id="g" gradientUnits="userSpaceOnUse" cx="5" cy="5" r="2" fx="1" fy="5"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></radialGradient>', '<circle cx="5" cy="5" r="5"/>' ],
	radial_squeezed: [ '<radialGradient id="g" cx=".25" cy=".5" r=".5" fx=".3" gradientTransform="rotate(20) scale(1 2)"><stop offset="0%" stop-color="white"/><stop offset="50%" stop-color="red"/><stop offset=" 100% " stop-color="black"/></radialGradient>', '<rect x="1" y="2" width="20" height="3" transform="rotate(30) scale(2 1)"/>' ],
	radial_flat: [ '<radialGradient id="g" gradientTransform="scale(1 0)"><stop stop-color="red"/></radialGradient>', '<circle r="5"/>' ],
	radial_no_radius: [ '<radialGradient id="g" r="0"><stop stop-color="red"/></radialGradient>', '<circle r="5"/>' ],
	no_stops: [ '<linearGradient id="g"/>', '<circle r="5"/>' ],
	missing: [ '', '<circle r="5"/>' ],
	bad_stop: [ '<linearGradient id="g"><stop stop-color="nope"/></linearGradient>', '<circle r="5"/>' ],
	quoted: [ '<linearGradient id="g"><stop stop-color="red"/></linearGradient>', '<circle r="5" style="fill:url(#g)"/>' ],
};

const xy = ( points ) => points.flatMap( ( p ) => [ p.x, p.y ] );

function style( s ) {

	return {
		color: s.color,
		display: s.display ?? null,
		fill: s.fill,
		fillOpacity: number( s.fillOpacity ),
		fillRule: s.fillRule ?? null,
		opacity: s.opacity === undefined ? null : number( s.opacity ),
		stroke: s.stroke ?? null,
		strokeOpacity: number( s.strokeOpacity ),
		strokeWidth: number( s.strokeWidth ),
		strokeLineJoin: s.strokeLineJoin,
		strokeLineCap: s.strokeLineCap,
		strokeMiterLimit: number( s.strokeMiterLimit ),
		visibility: s.visibility ?? null,
	};

}

function gradient( g ) {

	return {
		type: g.type,
		units: g.gradientUnits,
		spreadMethod: g.spreadMethod,
		transform: g.gradientTransform && numbers( g.gradientTransform.elements ),
		stops: g.stops.map( ( s ) => [ number( s.offset ), s.color, number( s.opacity ) ] ),
		at: numbers( g.type === 'linearGradient' ? [ g.x1, g.y1, g.x2, g.y2 ] : [ g.cx, g.cy, g.r, g.fx, g.fy ] ),
	};

}

const material = ( m ) => m && { color: m.color.getHex(), opacity: number( m.opacity ), transparent: m.transparent, side: m.side, depthWrite: m.depthWrite };

function texels( texture ) {

	const { width, height } = texture.image;
	const { data } = texture.image.getContext( '2d' ).getImageData( 0, 0, width, height );
	const samples = [];
	const step = 15;
	for ( let y = 0; y < height; y += step ) for ( let x = 0; x < width; x += step ) samples.push( ...data.subarray( ( y * width + x ) * 4, ( y * width + x ) * 4 + 4 ) );
	return { width, height, step, mipmaps: texture.generateMipmaps, minFilter: texture.minFilter, wrap: [ texture.wrapS, texture.wrapT ], matrix: numbers( texture.matrix.elements ), samples };

}

export const cases = async ( { addon } ) => {

	const { SVGLoader } = await addon( 'loaders/SVGLoader.js' );

	const strokes = ( path ) => path.subPaths.map( ( p ) => SVGLoader.pointsToStroke( p.getPoints(), path.userData.style ) );

	const describe = ( path ) => ( {
		id: path.userData.node.getAttribute( 'id' ),
		color: path.color.getHex(),
		style: style( path.userData.style ),
		transform: numbers( path.userData.transform.elements ),
		subPaths: path.subPaths.map( ( p ) => ( {
			autoClose: p.autoClose,
			curves: p.curves.map( ( c ) => c.type ).join( ' ' ),
			points: p.curves.map( ( c ) => numbers( xy( c.getPoints( 3 ) ) ) ),
		} ) ),
		shapes: path.toShapes().map( ( s ) => [ s.curves.length, s.holes.length ] ),
		stroke: material( SVGLoader.createStrokeMaterial( path ) ),
		strokes: strokes( path ).map( ( g ) => g && {
			position: numbers( g.attributes.position.array ),
			normal: f32( g.attributes.normal.array ),
			uv: f32( g.attributes.uv.array ),
		} ),
	} );

	// The sums of every `size`th number, which the last place of a sine, different
	// from one platform to another, does not change much.
	const sums = ( values, size ) => numbers( Array.from( { length: size }, ( _, i ) => values.reduce( ( sum, v, j ) => j % size === i ? sum + v : sum, 0 ) ) );
	// Nor does it decide whether two curves share a point.
	const distinct = ( points ) => points.filter( ( p, i ) => i === 0 || p.distanceTo( points[ i - 1 ] ) > 1e-6 );

	// A vendor file has too many paths to record each one's numbers.
	const summarize = ( path ) => [
		path.color.getHex(),
		number( path.userData.style.strokeWidth ),
		path.toShapes().map( ( s ) => 1 + s.holes.length ).join( ' ' ),
		path.subPaths.reduce( ( n, p ) => n + p.curves.length, 0 ),
		{ sums: sums( path.subPaths.flatMap( ( p ) => xy( distinct( p.getPoints() ) ) ), 2 ) },
		{ sums: sums( strokes( path ).flatMap( ( g ) => g ? [ ...g.attributes.position.array ] : [] ), 9 ) },
	];

	const parse = ( exact ) => ( text, options ) => {

		const loader = Object.assign( new SVGLoader(), options );
		const { paths, gradients, xml } = loader.parse( text );
		if ( xml.querySelector( 'parsererror' ) ) throw new Error( xml.textContent );
		return {
			paths: paths.map( ( p ) => exact ? describe( p ) : summarize( p ) ),
			gradients: Object.fromEntries( Object.entries( gradients ).map( ( [ k, v ] ) => [ k, gradient( v ) ] ) ),
		};

	};

	const joins = [ 'miter', 'miter-clip', 'round', 'bevel' ].flatMap( ( join ) => [ 'butt', 'round', 'square' ].map( ( cap ) => [ join, cap ] ) );
	const POLYLINES = [ 'M0 0L10 0 10 10', 'M0 0L10 0 10 -10 0 1', 'M0 0L10 0 0 1 9 9z', 'M0 0L10 0 10 10 0 10z', 'M0 0L1 0 1 1 0.5 -3', 'M0 0L5 0 9 0 9 0.0001 9 4', 'M0 0L0 10 10 10z', 'M0 0L1 1', 'M0 0L4 0 4 1 0 1 0 2 5 3', 'M1 2z', 'M1 2L1 2', 'M1 2L1.0001 2', 'M1 2', 'M0 0L9 0 9 .5 0 1' ];
	return [
		...ASSETS.map( ( name ) => ( { name, asset: `models/svg/${ name }.svg`, parse: parse( false ) } ) ),
		...Object.entries( SYNTHETIC ).map( ( [ name, input ] ) => ( { name, input, parse: parse( true ) } ) ),
		...[ 'mm', 'in', 'pc' ].map( ( defaultUnit ) => ( { name: `units_${ defaultUnit }`, input: SYNTHETIC.units, options: { defaultUnit, defaultDPI: 96 }, parse: parse( true ) } ) ),
		...joins.map( ( [ join, cap ] ) => ( {
			name: `stroke_${ join }_${ cap }`,
			input: svg( POLYLINES.map( ( p ) => `<path d="${ p }" stroke="red" stroke-width="2" stroke-linejoin="${ join }" stroke-linecap="${ cap }"/>` ).join( '' ) ),
			parse: parse( true ),
		} ) ),
		...Object.entries( BAKED ).map( ( [ name, [ defs, shape ] ] ) => ( {
			name: `baked_${ name }`,
			input: svg( `<defs>${ defs }</defs><g fill="url(#g)">${ shape }</g>` ),
			options: { baked: true },
			parse: ( text ) => {

				const m = SVGLoader.createFillMaterial( new SVGLoader().parse( text ).paths[ 0 ] );
				return { material: material( m ), map: m.map && texels( m.map ) };

			},
		} ) ),
	];

};
