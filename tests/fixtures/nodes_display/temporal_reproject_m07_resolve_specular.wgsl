// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct StructType0 {
	color : vec4<f32>,
	frameWeight : f32,
	weight : f32,
	confidence : f32
};

struct StructType1 {
	color : vec4<f32>,
	frameWeight : f32,
	tapConfidence : f32,
	minConfidence : f32
};

struct StructType2 {
	mean : vec4<f32>,
	stdColor : vec4<f32>,
	rayLength : f32,
	envProbability : f32,
	stdDevRayLength : f32
};

struct StructType3 {
	color : vec4<f32>,
	frameWeight : f32
};

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : f32,
	
};
var<private> output : OutputType;

// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_depth_2d;
@binding( 1 ) @group( 0 ) var nodeUniform1_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform1 : texture_2d<f32>;
@binding( 4 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 5 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;
@binding( 6 ) @group( 0 ) var nodeUniform5_sampler : sampler;
@binding( 7 ) @group( 0 ) var nodeUniform5 : texture_2d<f32>;
@binding( 8 ) @group( 0 ) var nodeUniform11 : texture_depth_2d;
@binding( 9 ) @group( 0 ) var nodeUniform12_sampler : sampler;
@binding( 10 ) @group( 0 ) var nodeUniform12 : texture_2d<f32>;
@binding( 11 ) @group( 0 ) var nodeUniform13_sampler : sampler;
@binding( 12 ) @group( 0 ) var nodeUniform13 : texture_2d<f32>;
@binding( 13 ) @group( 0 ) var nodeUniform15_sampler : sampler;
@binding( 14 ) @group( 0 ) var nodeUniform15 : texture_2d<f32>;

struct objectStruct {
	nodeUniform2 : vec2<f32>,
	nodeUniform4 : f32,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : mat4x4<f32>,
	nodeUniform8 : mat4x4<f32>,
	nodeUniform9 : mat4x4<f32>,
	nodeUniform10 : mat4x4<f32>,
	nodeUniform14 : mat4x4<f32>,
	nodeUniform16 : mat4x4<f32>,
	nodeUniform17 : u32,
	nodeUniform18 : f32,
	nodeUniform19 : f32
};
@binding( 3 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : vec4<f32>;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : vec4<f32>;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : StructType2;
var<private> nodeVar47 : f32;
var<private> nodeVar49 : vec3<f32>;
var<private> nodeVar50 : vec3<f32>;
var<private> nodeVar51 : vec3<f32>;
var<private> nodeVar52 : vec4<f32>;
var<private> nodeVar53 : vec2<f32>;
var<private> nodeVar54 : vec2<f32>;
var<private> nodeVar55 : StructType1;
var<private> nodeVar56 : vec4<f32>;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : f32;
var<private> nodeVar59 : StructType0;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : f32;
var<private> nodeVar63 : f32;
var<private> nodeVar64 : f32;
var<private> nodeVar65 : StructType0;
var<private> nodeVar66 : vec4<f32>;
var<private> nodeVar67 : vec4<f32>;
var<private> nodeVar68 : f32;
var<private> nodeVar69 : f32;
var<private> nodeVar70 : f32;
var<private> nodeVar71 : StructType0;
var<private> nodeVar72 : vec4<f32>;
var<private> nodeVar73 : vec4<f32>;
var<private> nodeVar74 : f32;
var<private> nodeVar75 : f32;
var<private> nodeVar76 : f32;
var<private> nodeVar77 : StructType0;
var<private> nodeVar78 : vec4<f32>;
var<private> nodeVar79 : vec4<f32>;
var<private> nodeVar80 : f32;
var<private> nodeVar81 : f32;
var<private> nodeVar82 : vec4<f32>;
var<private> nodeVar83 : f32;
var<private> nodeVar84 : f32;
var<private> nodeVar85 : f32;
var<private> nodeVar86 : vec2<f32>;
var<private> nodeVar87 : vec2<f32>;
var<private> nodeVar88 : StructType1;
var<private> nodeVar89 : vec4<f32>;
var<private> nodeVar90 : f32;
var<private> nodeVar91 : f32;
var<private> nodeVar92 : StructType0;
var<private> nodeVar93 : vec4<f32>;
var<private> nodeVar94 : vec4<f32>;
var<private> nodeVar95 : f32;
var<private> nodeVar96 : f32;
var<private> nodeVar97 : f32;
var<private> nodeVar98 : StructType0;
var<private> nodeVar99 : vec4<f32>;
var<private> nodeVar100 : vec4<f32>;
var<private> nodeVar101 : f32;
var<private> nodeVar102 : f32;
var<private> nodeVar103 : f32;
var<private> nodeVar104 : StructType0;
var<private> nodeVar105 : vec4<f32>;
var<private> nodeVar106 : vec4<f32>;
var<private> nodeVar107 : f32;
var<private> nodeVar108 : f32;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : StructType0;
var<private> nodeVar111 : vec4<f32>;
var<private> nodeVar112 : vec4<f32>;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : f32;
var<private> nodeVar115 : f32;
var<private> nodeVar116 : bool;
var<private> nodeVar117 : f32;
var<private> nodeVar118 : vec4<f32>;
var<private> nodeVar119 : vec3<f32>;
var<private> nodeVar120 : vec4<f32>;
var<private> nodeVar121 : StructType3;

// codes
fn fn144 ( screenTexel : vec2<i32>, beautySize : vec2<f32>, resolveSize : vec2<f32> ) -> vec2<i32> {

	


	return vec2<i32>( floor( ( ( vec2<f32>( screenTexel ) * beautySize ) / resolveSize ) ) );

}


fn fn34 ( color : vec4<f32> ) -> vec4<f32> {

	var nodeVar0 : vec4<f32>;


	nodeVar0 = select( vec4<f32>( 0.0 ), min( color, vec4<f32>( 65504.0 ) ), ( color > vec4<f32>( 0.0 ) ) );


	return nodeVar0;

}


fn fn145 ( worldPos : vec3<f32>, previousViewMatrix : mat4x4<f32>, previousProjectionMatrix : mat4x4<f32> ) -> vec2<f32> {

	var nodeVar0 : vec2<f32>;
	var nodeVar1 : vec4<f32>;
	var nodeVar2 : f32;

	nodeVar0 = vec2<f32>( -1.0, -1.0 );
	nodeVar1 = ( previousProjectionMatrix * ( previousViewMatrix * vec4<f32>( worldPos, 1.0 ) ) );
	nodeVar2 = nodeVar1.w;

	if ( ( abs( nodeVar2 ) > 0.00001 ) ) {

		nodeVar0 = ( ( ( nodeVar1.xyz / vec3<f32>( nodeVar2 ) ).xy * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) );
		nodeVar0.y = ( 1.0 - nodeVar0.y );
		

	}


	return nodeVar0;

}


fn fn148 ( rayOrig : vec3<f32>, rayLength : f32, cameraWorldPosition : vec3<f32>, previousViewMatrix : mat4x4<f32>, previousProjectionMatrix : mat4x4<f32> ) -> vec2<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = normalize( ( rayOrig - cameraWorldPosition ) );

	return fn145( ( rayOrig + ( nodeVar0 * vec3<f32>( rayLength ) ) ), previousViewMatrix, previousProjectionMatrix );

}


fn fn147 ( historyUV : vec2<f32>, resolution : vec2<f32> ) -> f32 {

	var nodeVar0 : vec2<f32>;
	var nodeVar1 : vec2<f32>;

	nodeVar0 = ( dpdx( historyUV ) * resolution );
	nodeVar1 = ( - dpdy( historyUV ) * resolution );
	let nodeConst0 = ( dot( nodeVar0, nodeVar0 ) + dot( nodeVar1, nodeVar1 ) );
	let nodeConst1 = ( ( nodeVar0.x * nodeVar1.y ) - ( nodeVar0.y * nodeVar1.x ) );

	return clamp( sqrt( max( ( ( nodeConst0 * 0.5 ) - sqrt( max( ( ( ( nodeConst0 * nodeConst0 ) * 0.25 ) - ( nodeConst1 * nodeConst1 ) ), 0.0 ) ) ), 0.0 ) ), 0.0, 1.0 );

}


fn fn146 ( history : vec4<f32>, boxMin : vec4<f32>, boxMax : vec4<f32> ) -> vec4<f32> {

	var nodeVar0 : vec4<f32>;

	let nodeConst0 = ( ( boxMax + boxMin ) * vec4<f32>( 0.5 ) );
	let nodeConst1 = ( history - nodeConst0 );
	let nodeConst2 = abs( ( nodeConst1 / ( ( ( boxMax - boxMin ) * vec4<f32>( 0.5 ) ) + vec4<f32>( 1e-7 ) ) ) );
	let nodeConst3 = max( max( max( nodeConst2.x, nodeConst2.y ), nodeConst2.z ), nodeConst2.w );

	if ( ( nodeConst3 > 1.0 ) ) {

		nodeVar0 = ( nodeConst0 + ( nodeConst1 / vec4<f32>( nodeConst3 ) ) );

	} else {

		nodeVar0 = history;

	}


	return nodeVar0;

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	let nodeConst0 = vec2<i32>( floor( ( fragCoord.xy - vec2<f32>( 0.5 ) ) ) );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst0, u32( 0u ) );
	nodeVar1 = nodeVar0;

	if ( ( nodeVar1 >= 1.0 ) ) {

		discard;
		

	}

	let nodeConst1 = fn144( nodeConst0, vec2<f32>( textureDimensions( nodeUniform1, 0 ) ), object.nodeUniform2 );
	nodeVar2 = textureLoad( nodeUniform1, nodeConst1, u32( 0u ) );
	nodeVar3 = fn34( nodeVar2 );
	nodeVar4 = textureLoad( nodeUniform3, nodeConst0, u32( 0u ) );
	nodeVar5 = ( ( nodeVar4.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) );
	let nodeConst2 = ( nodeVar3.xyz / vec3<f32>( ( ( ( dot( nodeVar3.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst3 = vec4<f32>( vec3<f32>( dot( nodeConst2, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst2, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst2, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar3.w );
	nodeVar6 = nodeConst3;
	nodeVar7 = ( nodeConst3 * nodeConst3 );
	nodeVar8 = 0.0;
	nodeVar9 = 0.0;
	nodeVar10 = 0.0;
	nodeVar11 = 0.0;
	nodeVar12 = textureLoad( nodeUniform5, ( nodeConst1 + vec2<i32>( 0, 0 ) ), u32( 0u ) );
	let nodeConst4 = max( nodeVar12.x, 0.0 );

	if ( ( nodeConst4 < 1000.0 ) ) {

		nodeVar8 = ( nodeVar8 + nodeConst4 );
		nodeVar9 = ( nodeVar9 + 1.0 );
		nodeVar13 = ( nodeConst4 - nodeVar10 );
		nodeVar10 = ( nodeVar10 + ( nodeVar13 / nodeVar9 ) );
		nodeVar11 = ( nodeVar11 + ( nodeVar13 * ( nodeConst4 - nodeVar10 ) ) );
		

	}

	nodeVar14 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( -1, -1 ) ), u32( 0u ) );
	nodeVar15 = fn34( nodeVar14 );
	let nodeConst5 = ( nodeVar15.xyz / vec3<f32>( ( ( ( dot( nodeVar15.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst6 = vec4<f32>( vec3<f32>( dot( nodeConst5, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst5, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst5, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar15.w );
	nodeVar6 = ( nodeVar6 + nodeConst6 );
	nodeVar7 = ( nodeVar7 + ( nodeConst6 * nodeConst6 ) );
	nodeVar16 = textureLoad( nodeUniform5, ( nodeConst1 + vec2<i32>( -1, -1 ) ), u32( 0u ) );
	let nodeConst7 = max( nodeVar16.x, 0.0 );

	if ( ( nodeConst7 < 1000.0 ) ) {

		nodeVar8 = ( nodeVar8 + nodeConst7 );
		nodeVar9 = ( nodeVar9 + 1.0 );
		nodeVar17 = ( nodeConst7 - nodeVar10 );
		nodeVar10 = ( nodeVar10 + ( nodeVar17 / nodeVar9 ) );
		nodeVar11 = ( nodeVar11 + ( nodeVar17 * ( nodeConst7 - nodeVar10 ) ) );
		

	}

	nodeVar18 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( -1, 1 ) ), u32( 0u ) );
	nodeVar19 = fn34( nodeVar18 );
	let nodeConst8 = ( nodeVar19.xyz / vec3<f32>( ( ( ( dot( nodeVar19.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst9 = vec4<f32>( vec3<f32>( dot( nodeConst8, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst8, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst8, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar19.w );
	nodeVar6 = ( nodeVar6 + nodeConst9 );
	nodeVar7 = ( nodeVar7 + ( nodeConst9 * nodeConst9 ) );
	nodeVar20 = textureLoad( nodeUniform5, ( nodeConst1 + vec2<i32>( -1, 1 ) ), u32( 0u ) );
	let nodeConst10 = max( nodeVar20.x, 0.0 );

	if ( ( nodeConst10 < 1000.0 ) ) {

		nodeVar8 = ( nodeVar8 + nodeConst10 );
		nodeVar9 = ( nodeVar9 + 1.0 );
		nodeVar21 = ( nodeConst10 - nodeVar10 );
		nodeVar10 = ( nodeVar10 + ( nodeVar21 / nodeVar9 ) );
		nodeVar11 = ( nodeVar11 + ( nodeVar21 * ( nodeConst10 - nodeVar10 ) ) );
		

	}

	nodeVar22 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 1, -1 ) ), u32( 0u ) );
	nodeVar23 = fn34( nodeVar22 );
	let nodeConst11 = ( nodeVar23.xyz / vec3<f32>( ( ( ( dot( nodeVar23.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst12 = vec4<f32>( vec3<f32>( dot( nodeConst11, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst11, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst11, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar23.w );
	nodeVar6 = ( nodeVar6 + nodeConst12 );
	nodeVar7 = ( nodeVar7 + ( nodeConst12 * nodeConst12 ) );
	nodeVar24 = textureLoad( nodeUniform5, ( nodeConst1 + vec2<i32>( 1, -1 ) ), u32( 0u ) );
	let nodeConst13 = max( nodeVar24.x, 0.0 );

	if ( ( nodeConst13 < 1000.0 ) ) {

		nodeVar8 = ( nodeVar8 + nodeConst13 );
		nodeVar9 = ( nodeVar9 + 1.0 );
		nodeVar25 = ( nodeConst13 - nodeVar10 );
		nodeVar10 = ( nodeVar10 + ( nodeVar25 / nodeVar9 ) );
		nodeVar11 = ( nodeVar11 + ( nodeVar25 * ( nodeConst13 - nodeVar10 ) ) );
		

	}

	nodeVar26 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 1, 1 ) ), u32( 0u ) );
	nodeVar27 = fn34( nodeVar26 );
	let nodeConst14 = ( nodeVar27.xyz / vec3<f32>( ( ( ( dot( nodeVar27.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst15 = vec4<f32>( vec3<f32>( dot( nodeConst14, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst14, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst14, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar27.w );
	nodeVar6 = ( nodeVar6 + nodeConst15 );
	nodeVar7 = ( nodeVar7 + ( nodeConst15 * nodeConst15 ) );
	nodeVar28 = textureLoad( nodeUniform5, ( nodeConst1 + vec2<i32>( 1, 1 ) ), u32( 0u ) );
	let nodeConst16 = max( nodeVar28.x, 0.0 );

	if ( ( nodeConst16 < 1000.0 ) ) {

		nodeVar8 = ( nodeVar8 + nodeConst16 );
		nodeVar9 = ( nodeVar9 + 1.0 );
		nodeVar29 = ( nodeConst16 - nodeVar10 );
		nodeVar10 = ( nodeVar10 + ( nodeVar29 / nodeVar9 ) );
		nodeVar11 = ( nodeVar11 + ( nodeVar29 * ( nodeConst16 - nodeVar10 ) ) );
		

	}

	nodeVar30 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 1, 0 ) ), u32( 0u ) );
	nodeVar31 = fn34( nodeVar30 );
	let nodeConst17 = ( nodeVar31.xyz / vec3<f32>( ( ( ( dot( nodeVar31.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst18 = vec4<f32>( vec3<f32>( dot( nodeConst17, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst17, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst17, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar31.w );
	nodeVar6 = ( nodeVar6 + nodeConst18 );
	nodeVar7 = ( nodeVar7 + ( nodeConst18 * nodeConst18 ) );
	nodeVar32 = textureLoad( nodeUniform5, ( nodeConst1 + vec2<i32>( 1, 0 ) ), u32( 0u ) );
	let nodeConst19 = max( nodeVar32.x, 0.0 );

	if ( ( nodeConst19 < 1000.0 ) ) {

		nodeVar8 = ( nodeVar8 + nodeConst19 );
		nodeVar9 = ( nodeVar9 + 1.0 );
		nodeVar33 = ( nodeConst19 - nodeVar10 );
		nodeVar10 = ( nodeVar10 + ( nodeVar33 / nodeVar9 ) );
		nodeVar11 = ( nodeVar11 + ( nodeVar33 * ( nodeConst19 - nodeVar10 ) ) );
		

	}

	nodeVar34 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 0, -1 ) ), u32( 0u ) );
	nodeVar35 = fn34( nodeVar34 );
	let nodeConst20 = ( nodeVar35.xyz / vec3<f32>( ( ( ( dot( nodeVar35.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst21 = vec4<f32>( vec3<f32>( dot( nodeConst20, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst20, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst20, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar35.w );
	nodeVar6 = ( nodeVar6 + nodeConst21 );
	nodeVar7 = ( nodeVar7 + ( nodeConst21 * nodeConst21 ) );
	nodeVar36 = textureLoad( nodeUniform5, ( nodeConst1 + vec2<i32>( 0, -1 ) ), u32( 0u ) );
	let nodeConst22 = max( nodeVar36.x, 0.0 );

	if ( ( nodeConst22 < 1000.0 ) ) {

		nodeVar8 = ( nodeVar8 + nodeConst22 );
		nodeVar9 = ( nodeVar9 + 1.0 );
		nodeVar37 = ( nodeConst22 - nodeVar10 );
		nodeVar10 = ( nodeVar10 + ( nodeVar37 / nodeVar9 ) );
		nodeVar11 = ( nodeVar11 + ( nodeVar37 * ( nodeConst22 - nodeVar10 ) ) );
		

	}

	nodeVar38 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 0, 1 ) ), u32( 0u ) );
	nodeVar39 = fn34( nodeVar38 );
	let nodeConst23 = ( nodeVar39.xyz / vec3<f32>( ( ( ( dot( nodeVar39.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst24 = vec4<f32>( vec3<f32>( dot( nodeConst23, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst23, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst23, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar39.w );
	nodeVar6 = ( nodeVar6 + nodeConst24 );
	nodeVar7 = ( nodeVar7 + ( nodeConst24 * nodeConst24 ) );
	nodeVar40 = textureLoad( nodeUniform5, ( nodeConst1 + vec2<i32>( 0, 1 ) ), u32( 0u ) );
	let nodeConst25 = max( nodeVar40.x, 0.0 );

	if ( ( nodeConst25 < 1000.0 ) ) {

		nodeVar8 = ( nodeVar8 + nodeConst25 );
		nodeVar9 = ( nodeVar9 + 1.0 );
		nodeVar41 = ( nodeConst25 - nodeVar10 );
		nodeVar10 = ( nodeVar10 + ( nodeVar41 / nodeVar9 ) );
		nodeVar11 = ( nodeVar11 + ( nodeVar41 * ( nodeConst25 - nodeVar10 ) ) );
		

	}

	nodeVar42 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( -1, 0 ) ), u32( 0u ) );
	nodeVar43 = fn34( nodeVar42 );
	let nodeConst26 = ( nodeVar43.xyz / vec3<f32>( ( ( ( dot( nodeVar43.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst27 = vec4<f32>( vec3<f32>( dot( nodeConst26, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst26, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst26, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar43.w );
	nodeVar6 = ( nodeVar6 + nodeConst27 );
	nodeVar7 = ( nodeVar7 + ( nodeConst27 * nodeConst27 ) );
	nodeVar44 = textureLoad( nodeUniform5, ( nodeConst1 + vec2<i32>( -1, 0 ) ), u32( 0u ) );
	let nodeConst28 = max( nodeVar44.x, 0.0 );

	if ( ( nodeConst28 < 1000.0 ) ) {

		nodeVar8 = ( nodeVar8 + nodeConst28 );
		nodeVar9 = ( nodeVar9 + 1.0 );
		nodeVar45 = ( nodeConst28 - nodeVar10 );
		nodeVar10 = ( nodeVar10 + ( nodeVar45 / nodeVar9 ) );
		nodeVar11 = ( nodeVar11 + ( nodeVar45 * ( nodeConst28 - nodeVar10 ) ) );
		

	}

	let nodeConst29 = ( nodeVar6 / vec4<f32>( 9.0 ) );

	if ( ( nodeVar9 < 0.5 ) ) {

		nodeVar47 = 10000.0;

	} else {

		nodeVar47 = ( nodeVar8 / max( nodeVar9, 0.0001 ) );

	}

	nodeVar46 = StructType2( nodeConst29, sqrt( max( ( ( nodeVar7 / vec4<f32>( 9.0 ) ) - ( nodeConst29 * nodeConst29 ) ), vec4<f32>( 0.0 ) ) ), nodeVar47, ( 1.0 - ( nodeVar9 / 9.0 ) ), max( sqrt( ( nodeVar11 / max( nodeVar9, 1.0 ) ) ), 0.001 ) );
	var nodeVar48 : StructType2 = nodeVar46;
	nodeVar49 = normalize( ( vec4<f32>( nodeVar5, 0.0 ) * object.nodeUniform6 ).xyz );
	let nodeConst30 = ( object.nodeUniform7 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVarying0.x, ( 1.0 - nodeVarying0.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar1 ), 1.0 ) );
	nodeVar50 = ( nodeConst30.xyz / vec3<f32>( nodeConst30.w ) );
	nodeVar51 = ( object.nodeUniform8 * vec4<f32>( nodeVar50, 1.0 ) ).xyz;
	nodeVar52 = textureLoad( nodeUniform5, nodeConst0, u32( 0u ) );
	nodeVar53 = ( nodeVarying0 - ( nodeVar52.xy * vec2<f32>( 0.5, -0.5 ) ) );
	nodeVar54 = ( ( nodeVar53 * object.nodeUniform2 ) - vec2<f32>( 0.5 ) );
	let nodeConst31 = vec2<i32>( floor( nodeVar54 ) );
	let nodeConst32 = ( nodeConst31 + vec2<i32>( 0, 0 ) );
	let nodeConst33 = ( ( vec2<f32>( nodeConst32 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar57 = textureLoad( nodeUniform11, nodeConst32, u32( 0u ) );
	let nodeConst34 = ( object.nodeUniform10 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst33.x, ( 1.0 - nodeConst33.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar57 ), 1.0 ) );
	let nodeConst35 = ( nodeConst34.xyz / vec3<f32>( nodeConst34.w ) );
	nodeVar58 = abs( dot( ( ( object.nodeUniform9 * vec4<f32>( nodeConst35, 1.0 ) ).xyz - nodeVar51 ), nodeVar49 ) );
	nodeVar58 = ( nodeVar58 / abs( nodeConst35.z ) );
	nodeVar60 = textureLoad( nodeUniform12, nodeConst32, u32( 0u ) );
	let nodeConst36 = fract( nodeVar54 );
	nodeVar61 = textureLoad( nodeUniform13, nodeConst32, u32( 0u ) );
	let nodeConst37 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar58 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar61.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform14 ).xyz ), nodeVar49 ) ) );
	let nodeConst38 = ( ( ( 1.0 - nodeConst36.x ) * ( 1.0 - nodeConst36.y ) ) * nodeConst37 );
	nodeVar62 = textureLoad( nodeUniform15, nodeConst32, u32( 0u ) ).x;
	nodeVar59 = StructType0( ( fn34( nodeVar60 ) * vec4<f32>( nodeConst38 ) ), ( nodeVar62 * nodeConst38 ), nodeConst38, nodeConst37 );
	let nodeConst39 = ( nodeConst31 + vec2<i32>( 1, 0 ) );
	let nodeConst40 = ( ( vec2<f32>( nodeConst39 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar63 = textureLoad( nodeUniform11, nodeConst39, u32( 0u ) );
	let nodeConst41 = ( object.nodeUniform10 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst40.x, ( 1.0 - nodeConst40.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar63 ), 1.0 ) );
	let nodeConst42 = ( nodeConst41.xyz / vec3<f32>( nodeConst41.w ) );
	nodeVar64 = abs( dot( ( ( object.nodeUniform9 * vec4<f32>( nodeConst42, 1.0 ) ).xyz - nodeVar51 ), nodeVar49 ) );
	nodeVar64 = ( nodeVar64 / abs( nodeConst42.z ) );
	nodeVar66 = textureLoad( nodeUniform12, nodeConst39, u32( 0u ) );
	nodeVar67 = textureLoad( nodeUniform13, nodeConst39, u32( 0u ) );
	let nodeConst43 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar64 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar67.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform14 ).xyz ), nodeVar49 ) ) );
	let nodeConst44 = ( ( nodeConst36.x * ( 1.0 - nodeConst36.y ) ) * nodeConst43 );
	nodeVar68 = textureLoad( nodeUniform15, nodeConst39, u32( 0u ) ).x;
	nodeVar65 = StructType0( ( fn34( nodeVar66 ) * vec4<f32>( nodeConst44 ) ), ( nodeVar68 * nodeConst44 ), nodeConst44, nodeConst43 );
	let nodeConst45 = ( nodeConst31 + vec2<i32>( 0, 1 ) );
	let nodeConst46 = ( ( vec2<f32>( nodeConst45 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar69 = textureLoad( nodeUniform11, nodeConst45, u32( 0u ) );
	let nodeConst47 = ( object.nodeUniform10 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst46.x, ( 1.0 - nodeConst46.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar69 ), 1.0 ) );
	let nodeConst48 = ( nodeConst47.xyz / vec3<f32>( nodeConst47.w ) );
	nodeVar70 = abs( dot( ( ( object.nodeUniform9 * vec4<f32>( nodeConst48, 1.0 ) ).xyz - nodeVar51 ), nodeVar49 ) );
	nodeVar70 = ( nodeVar70 / abs( nodeConst48.z ) );
	nodeVar72 = textureLoad( nodeUniform12, nodeConst45, u32( 0u ) );
	nodeVar73 = textureLoad( nodeUniform13, nodeConst45, u32( 0u ) );
	let nodeConst49 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar70 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar73.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform14 ).xyz ), nodeVar49 ) ) );
	let nodeConst50 = ( ( ( 1.0 - nodeConst36.x ) * nodeConst36.y ) * nodeConst49 );
	nodeVar74 = textureLoad( nodeUniform15, nodeConst45, u32( 0u ) ).x;
	nodeVar71 = StructType0( ( fn34( nodeVar72 ) * vec4<f32>( nodeConst50 ) ), ( nodeVar74 * nodeConst50 ), nodeConst50, nodeConst49 );
	let nodeConst51 = ( nodeConst31 + vec2<i32>( 1, 1 ) );
	let nodeConst52 = ( ( vec2<f32>( nodeConst51 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar75 = textureLoad( nodeUniform11, nodeConst51, u32( 0u ) );
	let nodeConst53 = ( object.nodeUniform10 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst52.x, ( 1.0 - nodeConst52.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar75 ), 1.0 ) );
	let nodeConst54 = ( nodeConst53.xyz / vec3<f32>( nodeConst53.w ) );
	nodeVar76 = abs( dot( ( ( object.nodeUniform9 * vec4<f32>( nodeConst54, 1.0 ) ).xyz - nodeVar51 ), nodeVar49 ) );
	nodeVar76 = ( nodeVar76 / abs( nodeConst54.z ) );
	nodeVar78 = textureLoad( nodeUniform12, nodeConst51, u32( 0u ) );
	nodeVar79 = textureLoad( nodeUniform13, nodeConst51, u32( 0u ) );
	let nodeConst55 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar76 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar79.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform14 ).xyz ), nodeVar49 ) ) );
	let nodeConst56 = ( ( nodeConst36.x * nodeConst36.y ) * nodeConst55 );
	nodeVar80 = textureLoad( nodeUniform15, nodeConst51, u32( 0u ) ).x;
	nodeVar77 = StructType0( ( fn34( nodeVar78 ) * vec4<f32>( nodeConst56 ) ), ( nodeVar80 * nodeConst56 ), nodeConst56, nodeConst55 );
	let nodeConst57 = ( ( ( nodeVar59.weight + nodeVar65.weight ) + nodeVar71.weight ) + nodeVar77.weight );
	let nodeConst58 = ( nodeConst57 > 0.01 );

	if ( nodeConst58 ) {

		nodeVar56 = ( ( ( ( nodeVar59.color + nodeVar65.color ) + nodeVar71.color ) + nodeVar77.color ) / vec4<f32>( nodeConst57 ) );

	} else {

		nodeVar56 = nodeVar3;

	}


	if ( nodeConst58 ) {

		nodeVar81 = ( ( ( ( nodeVar59.frameWeight + nodeVar65.frameWeight ) + nodeVar71.frameWeight ) + nodeVar77.frameWeight ) / nodeConst57 );

	} else {

		nodeVar81 = 1.0;

	}

	nodeVar55 = StructType1( nodeVar56, nodeVar81, max( max( nodeVar59.confidence, nodeVar65.confidence ), max( nodeVar71.confidence, nodeVar77.confidence ) ), min( min( nodeVar59.confidence, nodeVar65.confidence ), min( nodeVar71.confidence, nodeVar77.confidence ) ) );
	nodeVar82 = nodeVar55.color;
	nodeVar83 = nodeVar55.frameWeight;
	nodeVar84 = 1.0;
	nodeVar85 = 0.0;
	nodeVar86 = fn148( nodeVar51, nodeVar48.rayLength, object.nodeUniform8[ 3u ].xyz, object.nodeUniform14, object.nodeUniform16 );
	let nodeConst59 = clamp( ( length( ( ( nodeVarying0 - nodeVar53 ) * object.nodeUniform2 ) ) / 128.0 ), 0.0, 1.0 );
	nodeVar48.stdDevRayLength = ( 1.0 - min( ( ( nodeVar48.stdDevRayLength * min( ( nodeConst59 * 100.0 ), 1.0 ) ) * 3.5 ), 1.0 ) );
	nodeVar87 = ( ( nodeVar86 * object.nodeUniform2 ) - vec2<f32>( 0.5 ) );
	let nodeConst60 = vec2<i32>( floor( nodeVar87 ) );
	let nodeConst61 = ( nodeConst60 + vec2<i32>( 0, 0 ) );
	let nodeConst62 = ( ( vec2<f32>( nodeConst61 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar90 = textureLoad( nodeUniform11, nodeConst61, u32( 0u ) );
	let nodeConst63 = ( object.nodeUniform10 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst62.x, ( 1.0 - nodeConst62.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar90 ), 1.0 ) );
	let nodeConst64 = ( nodeConst63.xyz / vec3<f32>( nodeConst63.w ) );
	nodeVar91 = abs( dot( ( ( object.nodeUniform9 * vec4<f32>( nodeConst64, 1.0 ) ).xyz - nodeVar51 ), nodeVar49 ) );
	nodeVar91 = ( nodeVar91 / abs( nodeConst64.z ) );
	nodeVar93 = textureLoad( nodeUniform12, nodeConst61, u32( 0u ) );
	let nodeConst65 = fract( nodeVar87 );
	nodeVar94 = textureLoad( nodeUniform13, nodeConst61, u32( 0u ) );
	let nodeConst66 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar91 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar94.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform14 ).xyz ), nodeVar49 ) ) );
	let nodeConst67 = ( ( ( 1.0 - nodeConst65.x ) * ( 1.0 - nodeConst65.y ) ) * nodeConst66 );
	nodeVar95 = textureLoad( nodeUniform15, nodeConst61, u32( 0u ) ).x;
	nodeVar92 = StructType0( ( fn34( nodeVar93 ) * vec4<f32>( nodeConst67 ) ), ( nodeVar95 * nodeConst67 ), nodeConst67, nodeConst66 );
	let nodeConst68 = ( nodeConst60 + vec2<i32>( 1, 0 ) );
	let nodeConst69 = ( ( vec2<f32>( nodeConst68 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar96 = textureLoad( nodeUniform11, nodeConst68, u32( 0u ) );
	let nodeConst70 = ( object.nodeUniform10 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst69.x, ( 1.0 - nodeConst69.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar96 ), 1.0 ) );
	let nodeConst71 = ( nodeConst70.xyz / vec3<f32>( nodeConst70.w ) );
	nodeVar97 = abs( dot( ( ( object.nodeUniform9 * vec4<f32>( nodeConst71, 1.0 ) ).xyz - nodeVar51 ), nodeVar49 ) );
	nodeVar97 = ( nodeVar97 / abs( nodeConst71.z ) );
	nodeVar99 = textureLoad( nodeUniform12, nodeConst68, u32( 0u ) );
	nodeVar100 = textureLoad( nodeUniform13, nodeConst68, u32( 0u ) );
	let nodeConst72 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar97 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar100.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform14 ).xyz ), nodeVar49 ) ) );
	let nodeConst73 = ( ( nodeConst65.x * ( 1.0 - nodeConst65.y ) ) * nodeConst72 );
	nodeVar101 = textureLoad( nodeUniform15, nodeConst68, u32( 0u ) ).x;
	nodeVar98 = StructType0( ( fn34( nodeVar99 ) * vec4<f32>( nodeConst73 ) ), ( nodeVar101 * nodeConst73 ), nodeConst73, nodeConst72 );
	let nodeConst74 = ( nodeConst60 + vec2<i32>( 0, 1 ) );
	let nodeConst75 = ( ( vec2<f32>( nodeConst74 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar102 = textureLoad( nodeUniform11, nodeConst74, u32( 0u ) );
	let nodeConst76 = ( object.nodeUniform10 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst75.x, ( 1.0 - nodeConst75.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar102 ), 1.0 ) );
	let nodeConst77 = ( nodeConst76.xyz / vec3<f32>( nodeConst76.w ) );
	nodeVar103 = abs( dot( ( ( object.nodeUniform9 * vec4<f32>( nodeConst77, 1.0 ) ).xyz - nodeVar51 ), nodeVar49 ) );
	nodeVar103 = ( nodeVar103 / abs( nodeConst77.z ) );
	nodeVar105 = textureLoad( nodeUniform12, nodeConst74, u32( 0u ) );
	nodeVar106 = textureLoad( nodeUniform13, nodeConst74, u32( 0u ) );
	let nodeConst78 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar103 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar106.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform14 ).xyz ), nodeVar49 ) ) );
	let nodeConst79 = ( ( ( 1.0 - nodeConst65.x ) * nodeConst65.y ) * nodeConst78 );
	nodeVar107 = textureLoad( nodeUniform15, nodeConst74, u32( 0u ) ).x;
	nodeVar104 = StructType0( ( fn34( nodeVar105 ) * vec4<f32>( nodeConst79 ) ), ( nodeVar107 * nodeConst79 ), nodeConst79, nodeConst78 );
	let nodeConst80 = ( nodeConst60 + vec2<i32>( 1, 1 ) );
	let nodeConst81 = ( ( vec2<f32>( nodeConst80 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar108 = textureLoad( nodeUniform11, nodeConst80, u32( 0u ) );
	let nodeConst82 = ( object.nodeUniform10 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst81.x, ( 1.0 - nodeConst81.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar108 ), 1.0 ) );
	let nodeConst83 = ( nodeConst82.xyz / vec3<f32>( nodeConst82.w ) );
	nodeVar109 = abs( dot( ( ( object.nodeUniform9 * vec4<f32>( nodeConst83, 1.0 ) ).xyz - nodeVar51 ), nodeVar49 ) );
	nodeVar109 = ( nodeVar109 / abs( nodeConst83.z ) );
	nodeVar111 = textureLoad( nodeUniform12, nodeConst80, u32( 0u ) );
	nodeVar112 = textureLoad( nodeUniform13, nodeConst80, u32( 0u ) );
	let nodeConst84 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar109 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar112.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform14 ).xyz ), nodeVar49 ) ) );
	let nodeConst85 = ( ( nodeConst65.x * nodeConst65.y ) * nodeConst84 );
	nodeVar113 = textureLoad( nodeUniform15, nodeConst80, u32( 0u ) ).x;
	nodeVar110 = StructType0( ( fn34( nodeVar111 ) * vec4<f32>( nodeConst85 ) ), ( nodeVar113 * nodeConst85 ), nodeConst85, nodeConst84 );
	let nodeConst86 = ( ( ( nodeVar92.weight + nodeVar98.weight ) + nodeVar104.weight ) + nodeVar110.weight );
	let nodeConst87 = ( nodeConst86 > 0.01 );

	if ( nodeConst87 ) {

		nodeVar89 = ( ( ( ( nodeVar92.color + nodeVar98.color ) + nodeVar104.color ) + nodeVar110.color ) / vec4<f32>( nodeConst86 ) );

	} else {

		nodeVar89 = nodeVar3;

	}


	if ( nodeConst87 ) {

		nodeVar114 = ( ( ( ( nodeVar92.frameWeight + nodeVar98.frameWeight ) + nodeVar104.frameWeight ) + nodeVar110.frameWeight ) / nodeConst86 );

	} else {

		nodeVar114 = 1.0;

	}

	nodeVar88 = StructType1( nodeVar89, nodeVar114, max( max( nodeVar92.confidence, nodeVar98.confidence ), max( nodeVar104.confidence, nodeVar110.confidence ) ), min( min( nodeVar92.confidence, nodeVar98.confidence ), min( nodeVar104.confidence, nodeVar110.confidence ) ) );
	nodeVar116 = bool( object.nodeUniform17 );

	if ( ( ( ( ( ( nodeVar86.x >= 0.0 ) && ( nodeVar86.x <= 1.0 ) ) && ( nodeVar86.y >= 0.0 ) ) && ( nodeVar86.y <= 1.0 ) ) && nodeVar116 ) ) {

		nodeVar115 = nodeVar88.tapConfidence;

	} else {

		nodeVar115 = 0.0;

	}

	let nodeConst88 = ( ( ( nodeVar88.minConfidence * nodeVar48.stdDevRayLength ) * ( 1.0 - clamp( ( length( fwidth( nodeVar49 ) ) * 50.0 ), 0.0, 1.0 ) ) ) * nodeVar115 );
	let nodeConst89 = ( nodeConst88 * ( 1.0 - ( nodeVar48.envProbability * nodeVar48.envProbability ) ) );

	if ( ( ( ( ( nodeVar53.x >= 0.0 ) && ( nodeVar53.x <= 1.0 ) ) && ( nodeVar53.y >= 0.0 ) ) && ( nodeVar53.y <= 1.0 ) ) ) {

		nodeVar117 = nodeVar55.tapConfidence;

	} else {

		nodeVar117 = 0.0;

	}

	let nodeConst90 = ( ( 1.0 - nodeConst89 ) * nodeVar117 );
	let nodeConst91 = max( ( nodeConst89 + nodeConst90 ), 0.000001 );
	nodeVar118 = ( ( ( max( nodeVar88.color, vec4<f32>( 0.0 ) ) * vec4<f32>( nodeConst89 ) ) + ( max( nodeVar55.color, vec4<f32>( 0.0 ) ) * vec4<f32>( nodeConst90 ) ) ) / vec4<f32>( nodeConst91 ) );

	if ( ( ( ( nodeConst89 + nodeConst90 ) < 0.000001 ) || ( nodeVar118.w < 0.000001 ) ) ) {

		nodeVar118 = nodeVar3;
		nodeVar83 = 1.0;
		

	}

	nodeVar82 = nodeVar118;
	nodeVar84 = ( ( ( nodeVar115 * nodeConst89 ) + ( nodeVar117 * nodeConst90 ) ) / nodeConst91 );
	nodeVar85 = nodeConst88;
	let nodeConst92 = fn147( nodeVar53, object.nodeUniform2 );
	nodeVar84 = ( nodeVar84 * pow( nodeConst92, 2.0 ) );
	nodeVar119 = nodeVar82.xyz;
	let nodeConst93 = ( ( ( dot( nodeVar119, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform4 ) * 10.0 ) + 1.0 );
	let nodeConst94 = ( nodeVar119 / vec3<f32>( nodeConst93 ) );
	let nodeConst95 = ( 1.0 - nodeConst59 );
	let nodeConst96 = ( nodeVar48.stdColor * vec4<f32>( mix( 0.5, 1.0, ( nodeConst95 * nodeConst95 ) ) ) );
	let nodeConst97 = fn146( vec4<f32>( vec3<f32>( dot( nodeConst94, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst94, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst94, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar82.w ), ( nodeVar48.mean - nodeConst96 ), ( nodeVar48.mean + nodeConst96 ) );
	nodeVar120 = vec4<f32>( ( vec3<f32>( ( ( nodeConst97.xyz.x + nodeConst97.xyz.y ) - nodeConst97.xyz.z ), ( nodeConst97.xyz.x + nodeConst97.xyz.z ), ( ( nodeConst97.xyz.x - nodeConst97.xyz.y ) - nodeConst97.xyz.z ) ) * vec3<f32>( nodeConst93 ) ), nodeConst97.w );
	let nodeConst98 = ( ( object.nodeUniform18 * max( min( ( nodeConst59 * 10.0 ), 1.0 ), 0.25 ) ) * ( 1.0 + clamp( ( ( 1.0 - nodeConst92 ) + ( 1.0 - nodeVar85 ) ), 0.0, 1.0 ) ) );
	nodeVar82 = mix( nodeVar82, nodeVar120, nodeConst98 );
	nodeVar84 = ( nodeVar84 * exp( ( - ( ( length( ( nodeVar82.xyz - nodeVar120.xyz ) ) * nodeConst98 ) * 30.0 ) ) ) );
	nodeVar84 = ( nodeVar84 * mix( 1.0, ( ( nodeVar85 * 0.05 ) + 0.95 ), clamp( ( nodeConst59 * 100.0 ), 0.0, 1.0 ) ) );

	if ( ( nodeVar84 < 0.000001 ) ) {

		nodeVar82 = nodeVar3;
		

	}

	nodeVar121 = StructType3( nodeVar82, ( 1.0 / min( ( ( ( 1.0 / max( nodeVar83, 0.000001 ) ) * nodeVar84 ) + 1.0 ), object.nodeUniform19 ) ) );
	output.m0 = nodeVar121.color;
	output.m1 = nodeVar121.frameWeight;

	// result

	return output;

}
