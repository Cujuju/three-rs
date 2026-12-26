// Run the pinned three.js BufferGeometryUtils functions live under Node.
// Float32 arrays are returned as Uint32 bit words so the Rust test checks
// exact order, signed zero and single-bit equality. Index attributes carry
// their array kind (`U16` / `U32`), and failure cases capture the first
// `console.error` message emitted by three.js.
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const load = file => import( pathToFileURL( path.resolve( process.argv[ 2 ], file ) ) );
const {
	BoxGeometry, BufferGeometry, DataUtils,
	Float16BufferAttribute, Float32BufferAttribute,
	InstancedBufferAttribute,
	Int8BufferAttribute, Int16BufferAttribute, Int32BufferAttribute,
	InterleavedBuffer, InterleavedBufferAttribute,
	SphereGeometry,
	Uint8BufferAttribute, Uint8ClampedBufferAttribute,
	Uint16BufferAttribute, Uint32BufferAttribute,
} = await load( 'src/Three.Core.js' );
const {
	mergeAttributes, mergeGeometries, mergeVertices,
} = await load( 'examples/jsm/utils/BufferGeometryUtils.js' );

// Three.js logs to stdout when it clones an interleaved attribute; stdout is
// this script's JSON.
const print = console.log;
console.log = () => {};

// Capture console.error calls during negative cases so the test compares
// three.js' first error string against the Rust error text.
function captureErrors( fn ) {
	const errors = [];
	const orig = console.error;
	console.error = ( ...args ) => errors.push( args.map( String ).join( ' ' ) );
	try {
		return { value: fn(), error: errors[ 0 ] ?? null };
	} finally {
		console.error = orig;
	}
}

function getBufferId( data, map ) {
	if ( ! map.has( data ) ) map.set( data, map.size );
	return map.get( data );
}

function arrayKind( attr ) {
	const arr = attr.array;
	return attr.isFloat16BufferAttribute ? 'F16'
		: arr instanceof Float32Array ? 'F32'
		: arr instanceof Int8Array ? 'I8'
		: arr instanceof Uint8Array ? 'U8'
		: arr instanceof Uint8ClampedArray ? 'U8Clamped'
		: arr instanceof Int16Array ? 'I16'
		: arr instanceof Uint16Array ? 'U16'
		: arr instanceof Int32Array ? 'I32'
		: arr instanceof Uint32Array ? 'U32'
		: ( () => { throw new Error( 'unknown array ' + arr.constructor.name ); } )();
}

function serializeAttribute( attr, bufferIds = new Map() ) {
	if ( attr === null ) return null;
	const arr = attr.array;
	const kind = arrayKind( attr );
	const raw = arr instanceof Float32Array
		? Array.from( new Uint32Array( arr.buffer, arr.byteOffset, arr.length ) )
		: Array.from( arr );
	const interleaved = attr.isInterleavedBufferAttribute ? {
		bufferId: getBufferId( attr.data, bufferIds ),
		stride: attr.data.stride,
		offset: attr.offset,
	} : null;
	return {
		kind,
		itemSize: attr.itemSize,
		normalized: attr.normalized,
		instanced: Boolean( attr.isInstancedBufferAttribute ),
		count: attr.count,
		interleaved,
		raw,
	};
}

function serializeGeometry( geo ) {
	if ( geo === null ) return null;
	const bufferIds = new Map();
	const attributes = Object.entries( geo.attributes )
		.map( ( [ name, attr ] ) => [ name, serializeAttribute( attr, bufferIds ) ] );
	const morphAttributes = Object.entries( geo.morphAttributes )
		.map( ( [ name, list ] ) => [ name, list.map( a => serializeAttribute( a, bufferIds ) ) ] );
	return {
		index: geo.index ? serializeAttribute( geo.index, bufferIds ) : null,
		attributes,
		morphAttributes,
		morphTargetsRelative: geo.morphTargetsRelative,
		groups: geo.groups.map( g => [ g.start, g.count, g.materialIndex ] ),
		drawRange: [ geo.drawRange.start, Number.isFinite( geo.drawRange.count ) ? geo.drawRange.count : null ],
	};
}

function makeGeo( attrs, { index = null, morphs = {}, morphTargetsRelative = false, groups = [], drawRange = null } = {} ) {
	const g = new BufferGeometry();
	for ( const [ name, attr ] of Object.entries( attrs ) ) g.setAttribute( name, attr );
	if ( index !== null ) g.setIndex( index );
	for ( const [ name, list ] of Object.entries( morphs ) ) g.morphAttributes[ name ] = list;
	g.morphTargetsRelative = morphTargetsRelative;
	for ( const [ start, count, mat ] of groups ) g.addGroup( start, count, mat );
	if ( drawRange !== null ) g.setDrawRange( drawRange[ 0 ], drawRange[ 1 ] );
	return g;
}

const h = DataUtils.toHalfFloat;

// ---------------------------------------------------------------------------
// mergeGeometries cases
// ---------------------------------------------------------------------------
const mergeCases = [];
function addMerge( name, geometries, useGroups = false ) {
	const { value, error } = captureErrors( () => mergeGeometries( geometries, useGroups ) );
	mergeCases.push( {
		name,
		useGroups,
		inputs: geometries.map( serializeGeometry ),
		result: serializeGeometry( value ),
		error,
	} );
}

// 1. Indexed built-ins, with and without groups (inputs already have groups)
const box1 = new BoxGeometry( 1, 2, 3, 2, 1, 1 );
const box2 = new BoxGeometry( 2, 1, 1, 1, 2, 1 );
box2.translate( 3, - 1, 0.5 );
addMerge( 'indexed boxes no groups', [ box1, box2 ], false );
addMerge( 'indexed boxes with groups', [ box1, box2 ], true );

// 2. Non-indexed built-ins, with and without groups
const sphere1 = new SphereGeometry( 1.5, 6, 4 ).toNonIndexed();
const sphere2 = new SphereGeometry( 0.75, 5, 3 ).toNonIndexed();
sphere2.translate( - 2, 1, 0 );
addMerge( 'non-indexed spheres no groups', [ sphere1, sphere2 ], false );
addMerge( 'non-indexed spheres with groups', [ sphere1, sphere2 ], true );

// 3. Different attribute insertion order across geometries
const orderA = makeGeo( {
	position: new Float32BufferAttribute( [ 0, 0, 0, 1, 0, 0, 0, 1, 0 ], 3 ),
	normal: new Float32BufferAttribute( [ 0, 0, 1, 0, 0, 1, 0, 0, 1 ], 3 ),
	uv: new Float32BufferAttribute( [ 0, 0, 1, 0, 0, 1 ], 2 ),
} );
const orderB = makeGeo( {
	uv: new Float32BufferAttribute( [ 0.5, 0.5, 1, 1, 0, 1 ], 2 ),
	position: new Float32BufferAttribute( [ 2, 0, 0, 3, 0, 0, 2, 1, 0 ], 3 ),
	normal: new Float32BufferAttribute( [ 0, 1, 0, 0, 1, 0, 0, 1, 0 ], 3 ),
} );
addMerge( 'different attribute order', [ orderA, orderB ], true );

// 4. Morph attributes (multiple keys, multiple targets, morphTargetsRelative true)
const morphA = makeGeo(
	{
		position: new Float32BufferAttribute( [ 0, 0, 0, 1, 0, 0, 0, 1, 0 ], 3 ),
		normal: new Float32BufferAttribute( [ 0, 0, 1, 0, 0, 1, 0, 0, 1 ], 3 ),
	},
	{
		index: [ 0, 1, 2 ],
		morphs: {
			position: [
				new Float32BufferAttribute( [ 0, 0, 1, 1, 0, 1, 0, 1, 1 ], 3 ),
				new Float32BufferAttribute( [ 0, 2, 0, 1, 2, 0, 0, 3, 0 ], 3 ),
			],
			normal: [
				new Float32BufferAttribute( [ 1, 0, 0, 1, 0, 0, 1, 0, 0 ], 3 ),
			],
		},
		morphTargetsRelative: true,
	}
);
const morphB = makeGeo(
	{
		position: new Float32BufferAttribute( [ 2, 0, 0, 3, 0, 0, 2, 1, 0 ], 3 ),
		normal: new Float32BufferAttribute( [ 0, 1, 0, 0, 1, 0, 0, 1, 0 ], 3 ),
	},
	{
		index: [ 2, 1, 0 ],
		morphs: {
			normal: [
				new Float32BufferAttribute( [ 0, 0, - 1, 0, 0, - 1, 0, 0, - 1 ], 3 ),
			],
			position: [
				new Float32BufferAttribute( [ 2, 0, 2, 3, 0, 2, 2, 1, 2 ], 3 ),
				new Float32BufferAttribute( [ 2, 4, 0, 3, 4, 0, 2, 5, 0 ], 3 ),
			],
		},
		morphTargetsRelative: true,
	}
);
addMerge( 'morph targets relative true', [ morphA, morphB ], true );

// 5. Empty morph target arrays
const emptyMorphA = makeGeo(
	{ position: new Float32BufferAttribute( [ 0, 0, 0, 1, 0, 0 ], 3 ) },
	{ morphs: { position: [] } }
);
const emptyMorphB = makeGeo(
	{ position: new Float32BufferAttribute( [ 2, 0, 0, 3, 0, 0 ], 3 ) },
	{ morphs: { position: [] } }
);
addMerge( 'empty morph target arrays', [ emptyMorphA, emptyMorphB ], false );

// 6. Non-f32 and normalized attributes
const typedA = makeGeo( {
	position: new Float32BufferAttribute( [ - 0, 1, 2, 3, 4, 5 ], 3 ),
	c_i8: new Int8BufferAttribute( [ - 128, 0, 127, - 1, 64, - 64 ], 3, true ),
	c_u8: new Uint8BufferAttribute( [ 0, 128, 255, 10, 20, 30 ], 3, true ),
	c_u8c: new Uint8ClampedBufferAttribute( [ 0, 100, 255, 5, 15, 25 ], 3, false ),
	c_i16: new Int16BufferAttribute( [ - 32768, 32767, 1, - 1 ], 2, true ),
	c_u16: new Uint16BufferAttribute( [ 0, 65535, 1000, 2000 ], 2, false ),
	c_i32: new Int32BufferAttribute( [ - 100000, 100000 ], 1, false ),
	c_u32: new Uint32BufferAttribute( [ 0, 4000000000 ], 1, false ),
	c_f16: new Float16BufferAttribute( [ h( 0.5 ), h( - 1.25 ), h( 3.5 ), h( 0 ) ], 2, false ),
} );
const typedB = makeGeo( {
	position: new Float32BufferAttribute( [ 6, 7, 8 ], 3 ),
	c_i8: new Int8BufferAttribute( [ 12, - 34, 56 ], 3, true ),
	c_u8: new Uint8BufferAttribute( [ 77, 88, 99 ], 3, true ),
	c_u8c: new Uint8ClampedBufferAttribute( [ 42, 43, 44 ], 3, false ),
	c_i16: new Int16BufferAttribute( [ 100, - 200 ], 2, true ),
	c_u16: new Uint16BufferAttribute( [ 300, 400 ], 2, false ),
	c_i32: new Int32BufferAttribute( [ 500 ], 1, false ),
	c_u32: new Uint32BufferAttribute( [ 600 ], 1, false ),
	c_f16: new Float16BufferAttribute( [ h( - 0.5 ), h( 2.0 ) ], 2, false ),
} );
addMerge( 'all typed and normalized attributes', [ typedA, typedB ], false );

// 7. Interleaved attributes (all interleaved -> succeeds, de-interleaves via getComponent/setComponent)
const ib1 = new InterleavedBuffer( new Float32Array( [
	99, 0, 0, 0, 0, 0, 1,
	88, 1, 0, 0, 0, 1, 0,
] ), 7 );
const ib2 = new InterleavedBuffer( new Float32Array( [
	77, 2, 0, 0, 1, 0, 0,
] ), 7 );
const ibNorm1 = new InterleavedBuffer( new Int8Array( [ - 128, 127, 0, 55, 10, - 10, 20, 66 ] ), 4 );
const ibNorm2 = new InterleavedBuffer( new Int8Array( [ - 128, - 64, 64, 77 ] ), 4 );
const interleavedGeo1 = makeGeo( {
	position: new InterleavedBufferAttribute( ib1, 3, 1, false ),
	normal: new InterleavedBufferAttribute( ib1, 3, 4, false ),
	color: new InterleavedBufferAttribute( ibNorm1, 3, 0, true ),
} );
const interleavedGeo2 = makeGeo( {
	position: new InterleavedBufferAttribute( ib2, 3, 1, false ),
	normal: new InterleavedBufferAttribute( ib2, 3, 4, false ),
	color: new InterleavedBufferAttribute( ibNorm2, 3, 0, true ),
} );
addMerge( 'all interleaved attributes with norm i8', [ interleavedGeo1, interleavedGeo2 ], true );

// 8. Out-of-range interleaved read (offset + itemSize > stride) and short instanced attributes
const oobIb = new InterleavedBuffer( new Float32Array( [ 1, 2, 3, 4 ] ), 2 );
addMerge( 'interleaved oob read', [
	makeGeo( { position: new InterleavedBufferAttribute( oobIb, 3, 0, false ) } ),
	makeGeo( { position: new InterleavedBufferAttribute( oobIb, 3, 0, false ) } ),
], false );
addMerge( 'short instanced attributes', [
	makeGeo( {
		position: new Float32BufferAttribute( [ 0, 0, 0, 1, 0, 0 ], 3 ),
		inst: new InstancedBufferAttribute( new Float32Array( [ 42 ] ), 1 ),
	} ),
	makeGeo( {
		position: new Float32BufferAttribute( [ 2, 0, 0, 3, 0, 0 ], 3 ),
		inst: new InstancedBufferAttribute( new Float32Array( [ 99, 100 ] ), 1 ),
	} ),
], false );

// 9. Mixed interleaved and plain -> rejected by three.js (gpuType mismatch)
const plainMatch = makeGeo( {
	position: new Float32BufferAttribute( [ 2, 0, 0 ], 3 ),
	normal: new Float32BufferAttribute( [ 1, 0, 0 ], 3 ),
	color: new Int8BufferAttribute( [ - 128, - 64, 64 ], 3, true ),
} );
addMerge( 'reject mixed interleaved and plain', [ interleavedGeo1, plainMatch ], false );
addMerge( 'reject mixed plain and interleaved', [ plainMatch, interleavedGeo1 ], false );

// 10. Failure cases (every console.error branch verified verbatim)
addMerge( 'reject mixed indexed and non-indexed', [ box1, sphere1 ], false );
addMerge( 'reject extra attribute', [
	makeGeo( { position: new Float32BufferAttribute( [ 0, 0, 0 ], 3 ) } ),
	makeGeo( {
		position: new Float32BufferAttribute( [ 1, 0, 0 ], 3 ),
		uv: new Float32BufferAttribute( [ 0, 0 ], 2 ),
	} ),
], false );
addMerge( 'reject missing attribute', [
	makeGeo( {
		position: new Float32BufferAttribute( [ 0, 0, 0 ], 3 ),
		uv: new Float32BufferAttribute( [ 0, 0 ], 2 ),
	} ),
	makeGeo( { position: new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) } ),
], false );
addMerge( 'reject morphTargetsRelative mismatch', [
	makeGeo( { position: new Float32BufferAttribute( [ 0, 0, 0 ], 3 ) }, { morphTargetsRelative: true } ),
	makeGeo( { position: new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) }, { morphTargetsRelative: false } ),
], false );
addMerge( 'reject extra morph attribute', [
	makeGeo( { position: new Float32BufferAttribute( [ 0, 0, 0 ], 3 ) } ),
	makeGeo( { position: new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) }, { morphs: { position: [ new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) ] } } ),
], false );
addMerge( 'reject missing morph attribute', [
	makeGeo( { position: new Float32BufferAttribute( [ 0, 0, 0 ], 3 ) }, { morphs: { position: [ new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) ] } } ),
	makeGeo( { position: new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) } ),
], false );
addMerge( 'reject morph target count mismatch', [
	makeGeo( { position: new Float32BufferAttribute( [ 0, 0, 0 ], 3 ) }, { morphs: { position: [ new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) ] } } ),
	makeGeo( { position: new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) }, { morphs: { position: [] } } ),
], false );
addMerge( 'reject itemSize mismatch', [
	makeGeo( { position: new Float32BufferAttribute( [ 0, 0, 0 ], 3 ) } ),
	makeGeo( { position: new Float32BufferAttribute( [ 1, 0 ], 2 ) } ),
], false );
addMerge( 'reject normalized mismatch', [
	makeGeo( { color: new Uint8BufferAttribute( [ 0, 128, 255 ], 3, true ) } ),
	makeGeo( { color: new Uint8BufferAttribute( [ 0, 128, 255 ], 3, false ) } ),
], false );
addMerge( 'reject array kind mismatch', [
	makeGeo( { color: new Uint8BufferAttribute( [ 0, 128, 255 ], 3, false ) } ),
	makeGeo( { color: new Int8BufferAttribute( [ 0, 12, 34 ], 3, false ) } ),
], false );
addMerge( 'reject useGroups without index or position', [
	makeGeo( { uv: new Float32BufferAttribute( [ 0, 0, 1, 1 ], 2 ) } ),
], true );
addMerge( 'reject morph attribute itemSize mismatch', [
	makeGeo( { position: new Float32BufferAttribute( [ 0, 0, 0 ], 3 ) }, { morphs: { position: [ new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) ] } } ),
	makeGeo( { position: new Float32BufferAttribute( [ 1, 0, 0 ], 3 ) }, { morphs: { position: [ new Float32BufferAttribute( [ 1, 0 ], 2 ) ] } } ),
], false );

// 11. Compact 65535 index boundary cases (max index 65534 -> U16, 65535 -> U32)
// Inputs are synthesised identically on both sides from (countA, countB) so we
// do not ship 130k zeros through JSON.
const indexLimitCases = [];
for ( const [ name, countA, countB ] of [
	[ 'max index 65534 stays U16', 32767, 32768 ],
	[ 'max index 65535 promotes to U32', 32768, 32768 ],
] ) {
	const gA = makeGeo(
		{ position: new Float32BufferAttribute( new Float32Array( countA * 3 ), 3 ) },
		{ index: [ 0, 1, countA - 1 ] }
	);
	const gB = makeGeo(
		{ position: new Float32BufferAttribute( new Float32Array( countB * 3 ), 3 ) },
		{ index: [ 0, 1, countB - 1 ] }
	);
	const merged = mergeGeometries( [ gA, gB ], true );
	indexLimitCases.push( {
		name,
		countA,
		countB,
		indexKind: arrayKind( merged.index ),
		indexValues: Array.from( merged.index.array ),
	} );
}

// ---------------------------------------------------------------------------
// mergeAttributes direct cases
// ---------------------------------------------------------------------------
const attrCases = [];
function addAttrMerge( name, attrs ) {
	const { value, error } = captureErrors( () => mergeAttributes( attrs ) );
	attrCases.push( {
		name,
		inputs: attrs.map( a => serializeAttribute( a ) ),
		result: serializeAttribute( value ),
		error,
	} );
}
addAttrMerge( 'f32 itemSize 3', [
	new Float32BufferAttribute( [ 1, - 0, 3 ], 3 ),
	new Float32BufferAttribute( [ 4, 5, 6, 7, 8, 9 ], 3 ),
] );
addAttrMerge( 'u16 itemSize 4 normalized', [
	new Uint16BufferAttribute( [ 0, 100, 32768, 65535 ], 4, true ),
	new Uint16BufferAttribute( [ 1, 2, 3, 4 ], 4, true ),
] );
addAttrMerge( 'interleaved f32 itemSize 2', [
	new InterleavedBufferAttribute( new InterleavedBuffer( new Float32Array( [ 9, 1, 2, 8, 3, 4 ] ), 3 ), 2, 1, false ),
	new InterleavedBufferAttribute( new InterleavedBuffer( new Float32Array( [ 7, 5, 6 ] ), 3 ), 2, 1, false ),
] );
addAttrMerge( 'reject itemSize mismatch', [
	new Float32BufferAttribute( [ 1, 2, 3 ], 3 ),
	new Float32BufferAttribute( [ 4, 5 ], 2 ),
] );
addAttrMerge( 'reject kind mismatch', [
	new Uint8BufferAttribute( [ 1, 2 ], 2, false ),
	new Uint8ClampedBufferAttribute( [ 3, 4 ], 2, false ),
] );
addAttrMerge( 'reject normalized mismatch', [
	new Int16BufferAttribute( [ 1, 2 ], 2, true ),
	new Int16BufferAttribute( [ 3, 4 ], 2, false ),
] );
addAttrMerge( 'reject mixed interleaved and plain', [
	new InterleavedBufferAttribute( new InterleavedBuffer( new Float32Array( [ 1, 2, 3 ] ), 3 ), 3, 0, false ),
	new Float32BufferAttribute( [ 4, 5, 6 ], 3 ),
] );

// ---------------------------------------------------------------------------
// mergeVertices cases
// ---------------------------------------------------------------------------
const vertexCases = [];
function addMergeVertices( name, geometry, tolerance ) {
	const result = tolerance === undefined
		? mergeVertices( geometry )
		: mergeVertices( geometry, tolerance );
	vertexCases.push( {
		name,
		tolerance: tolerance === undefined ? null : ( Number.isFinite( tolerance ) ? tolerance : String( tolerance ) ),
		input: serializeGeometry( geometry ),
		result: serializeGeometry( result ),
	} );
}

// 1. Built-ins: non-indexed BoxGeometry, indexed BoxGeometry, SphereGeometry
addMergeVertices( 'box non-indexed default tol', new BoxGeometry( 1, 2, 3, 2, 2, 1 ).toNonIndexed() );
addMergeVertices( 'box indexed default tol', new BoxGeometry( 1, 2, 3, 2, 2, 1 ) );
addMergeVertices( 'sphere non-indexed tol 1e-3', new SphereGeometry( 1.2, 7, 5 ).toNonIndexed(), 1e-3 );

// 2. Tolerance boundaries, negative zero, asymmetric zero bucket, negative values
const boundaryGeo = makeGeo( {
	position: new Float32BufferAttribute( [
		0.0, 0, 0,
		- 0.0, 0, 0,
		- 0.00006, 0, 0,
		- 0.00014, 0, 0,
		- 0.00016, 0, 0,
		0.00004, 0, 0,
		0.00006, 0, 0,
		- 1.0, 0, 0,
		- 1.00004, 0, 0,
		- 1.00006, 0, 0,
		- 0.99996, 0, 0,
		1.0, 0, 0,
		1.00004, 0, 0,
		1.00006, 0, 0,
	], 3 ),
} );
for ( const tol of [ undefined, 0, - 1, 1e-6, 0.0003, 0.1, 1.0, 10.0, Infinity, NaN ] ) {
	addMergeVertices( `boundary tol=${tol}`, boundaryGeo, tol );
}

// 3. NaN and +/-Infinity
addMergeVertices( 'nan and infinities', makeGeo( {
	position: new Float32BufferAttribute( [
		NaN, 0, 0,
		NaN, 0, 0,
		Infinity, 0, 0,
		- Infinity, 0, 0,
		Infinity, 0, 0,
	], 3 ),
} ), 1e-4 );

// 4. Multiple attributes: same position, different UV/normal stay distinct
addMergeVertices( 'multi attribute seam separation', makeGeo( {
	position: new Float32BufferAttribute( [
		0, 0, 0,
		0, 0, 0,
		0, 0, 0,
		1, 0, 0,
	], 3 ),
	normal: new Float32BufferAttribute( [
		0, 0, 1,
		0, 0, 1,
		0, 1, 0,
		0, 0, 1,
	], 3 ),
	uv: new Float32BufferAttribute( [
		0, 0,
		1, 0,
		0, 0,
		0, 0,
	], 2 ),
} ), 1e-4 );

// 5. Indexed with unused vertices, groups and drawRange
addMergeVertices( 'indexed unused vertices with groups and drawRange', makeGeo(
	{
		position: new Float32BufferAttribute( [
			99, 99, 99,
			1, 0, 0,
			2, 0, 0,
			1, 0, 0,
			3, 0, 0,
		], 3 ),
	},
	{
		index: [ 3, 2, 1, 4, 3, 2 ],
		groups: [ [ 0, 3, 2 ], [ 3, 3, 5 ] ],
		drawRange: [ 1, 4 ],
	}
), 1e-4 );

// 6. Morph attributes + morphTargetsRelative preserved
addMergeVertices( 'morph attributes and morphTargetsRelative', makeGeo(
	{
		position: new Float32BufferAttribute( [
			0, 0, 0,
			1, 0, 0,
			0, 0, 0,
			0, 1, 0,
		], 3 ),
	},
	{
		morphs: {
			position: [
				new Float32BufferAttribute( [
					0, 0, 5,
					1, 0, 5,
					9, 9, 9,
					0, 1, 5,
				], 3 ),
				new Float32BufferAttribute( [
					0, 2, 0,
					1, 2, 0,
					8, 8, 8,
					0, 3, 0,
				], 3 ),
			],
		},
		morphTargetsRelative: true,
	}
), 1e-4 );

// 7. Non-f32 and normalized attributes (including Int8 -128 merging with -127)
addMergeVertices( 'typed and normalized attributes', makeGeo( {
	position: new Float32BufferAttribute( [ 0, 0, 0, 0, 0, 0, 1, 0, 0 ], 3 ),
	c_i8: new Int8BufferAttribute( [ - 128, 127, 0, - 127, 127, 0, 10, 20, 30 ], 3, true ),
	c_u8: new Uint8BufferAttribute( [ 0, 255, 0, 255, 128, 64 ], 2, true ),
	c_u8c: new Uint8ClampedBufferAttribute( [ 5, 5, 6 ], 1, false ),
	c_i16: new Int16BufferAttribute( [ - 1000, - 1000, 2000 ], 1, true ),
	c_u16: new Uint16BufferAttribute( [ 500, 500, 600 ], 1, false ),
	c_i32: new Int32BufferAttribute( [ - 10, - 10, 20 ], 1, false ),
	c_u32: new Uint32BufferAttribute( [ 100, 100, 200 ], 1, false ),
	c_f16: new Float16BufferAttribute( [ h( 1.5 ), h( 2.5 ), h( 1.5 ), h( 2.5 ), h( - 3.0 ), h( 0.25 ) ], 2, false ),
} ), 1e-4 );

// 8. Interleaved attributes with shared buffer, padding, and interleaved morph attribute
const mvShared = new InterleavedBuffer( new Float32Array( [
	100, 0, 0, 0, 0, 0, 1,
	200, 1, 0, 0, 0, 0, 1,
	300, 0, 0, 0, 0, 0, 1,
	400, 0, 0, 0, 0, 1, 0,
] ), 7 );
const mvMorph = new InterleavedBuffer( new Float32Array( [
	11, 0, 1, 0,
	22, 1, 1, 0,
	33, 9, 9, 9,
	44, 0, 2, 0,
] ), 4 );
addMergeVertices( 'interleaved shared buffer with padding and morph', makeGeo(
	{
		position: new InterleavedBufferAttribute( mvShared, 3, 1, false ),
		normal: new InterleavedBufferAttribute( mvShared, 3, 4, false ),
	},
	{
		morphs: {
			position: [ new InterleavedBufferAttribute( mvMorph, 3, 1, false ) ],
		},
	}
), 1e-4 );

// 9. Empty geometry with empty position
addMergeVertices( 'empty position', makeGeo( {
	position: new Float32BufferAttribute( [], 3 ),
} ), 1e-4 );

// 10. Out-of-range reads and writes: shorter instanced/plain/F16/interleaved
// attributes, smaller morph itemSize/count, reordered short attrs, oob index
addMergeVertices( 'short instanced float int and f16 attributes', makeGeo( {
	position: new Float32BufferAttribute( [ 0, 0, 0, 1, 0, 0, 2, 0, 0, 0, 0, 0 ], 3 ),
	instF: new InstancedBufferAttribute( new Float32Array( [ 10, 20 ] ), 1 ),
	instU8: new InstancedBufferAttribute( new Uint8Array( [ 5, 6 ] ), 1 ),
	instNormI8: new InstancedBufferAttribute( new Int8Array( [ 64, - 64 ] ), 1, true ),
	shortF16: new Float16BufferAttribute( [ h( 0 ), h( 1.5 ) ], 1 ),
} ), 1e-4 );

addMergeVertices( 'reordered short float and int attrs', makeGeo(
	{
		position: new Float32BufferAttribute( [ 0, 0, 0, 1, 0, 0, 2, 0, 0 ], 3 ),
		shortF: new Float32BufferAttribute( [ 10 ], 1 ),
		shortI: new Int16BufferAttribute( [ 7 ], 1 ),
	},
	{ index: [ 2, 0, 1 ] }
), 1e-4 );

addMergeVertices( 'morph target with smaller itemSize and shorter count', makeGeo(
	{
		position: new Float32BufferAttribute( [ 0, 0, 0, 1, 0, 0, 0, 0, 0, 2, 0, 0 ], 3 ),
	},
	{
		morphs: {
			position: [
				new Float32BufferAttribute( [ 10, 11, 20, 21, 30, 31, 40, 41 ], 2 ),
				new Float32BufferAttribute( [ 1, 2, 3, 4, 5, 6 ], 3 ),
				new Uint8BufferAttribute( [ 7, 8, 9, 10, 11, 12 ], 3 ),
			],
		},
	}
), 1e-4 );

addMergeVertices( 'out-of-range vertex index', makeGeo(
	{
		position: new Float32BufferAttribute( [ 1, 2, 3, 4, 5, 6 ], 3 ),
	},
	{ index: [ 0, 5, 1, 6 ] }
), 1e-4 );

addMergeVertices( 'short interleaved attribute', makeGeo( {
	position: new Float32BufferAttribute( [ 0, 0, 0, 1, 0, 0, 2, 0, 0 ], 3 ),
	shortIb: new InterleavedBufferAttribute( new InterleavedBuffer( new Float32Array( [ 1, 2, 3, 4 ] ), 2 ), 2, 0, false ),
} ), 1e-4 );

// An interleaved index whose last item is past the end of its array
addMergeVertices( 'out-of-range interleaved index', makeGeo(
	{
		position: new Float32BufferAttribute( [ 1, 2, 3, 4, 5, 6 ], 3 ),
	},
	{ index: new InterleavedBufferAttribute( new InterleavedBuffer( new Uint16Array( [ 0, 1 ] ), 1 ), 1, 1, false ) }
), 1e-4 );

// A missing Float16 element reads 0, so the two vertices are equal
addMergeVertices( 'short f16 attribute equal to zero', makeGeo( {
	position: new Float32BufferAttribute( [ 0, 0, 0, 0, 0, 0 ], 3 ),
	shortF16: new Float16BufferAttribute( [ h( 0 ) ], 1 ),
} ), 1e-4 );

// Values beyond 64-bit integers, and NaN against 0, stay distinct
addMergeVertices( 'huge values and nan next to zero', makeGeo( {
	position: new Float32BufferAttribute( [ 1e30, 0, 0, 2e30, 0, 0, 0, 0, 0, NaN, 0, 0 ], 3 ),
} ), 1e-4 );

// 11. mergeVertices 65535 index boundary cases (65535 -> U16, 65536 -> U32)
const vertexIndexLimitCases = [];
for ( const [ name, count ] of [
	[ '65535 unique vertices stays U16', 65535 ],
	[ '65536 unique vertices promotes to U32', 65536 ],
] ) {
	const arr = new Uint32Array( count );
	for ( let i = 0; i < count; i ++ ) arr[ i ] = i;
	const g = makeGeo( { position: new Uint32BufferAttribute( arr, 1 ) } );
	const merged = mergeVertices( g, 0.1 );
	vertexIndexLimitCases.push( {
		name,
		count,
		indexKind: arrayKind( merged.index ),
		indexCount: merged.index.count,
		firstIndex: merged.index.getX( 0 ),
		lastIndex: merged.index.getX( merged.index.count - 1 ),
	} );
}

print( JSON.stringify( {
	mergeCases,
	indexLimitCases,
	attrCases,
	vertexCases,
	vertexIndexLimitCases,
} ) );
