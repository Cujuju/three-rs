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
@binding( 6 ) @group( 0 ) var nodeUniform7_sampler : sampler;
@binding( 7 ) @group( 0 ) var nodeUniform7 : texture_2d<f32>;
@binding( 8 ) @group( 0 ) var nodeUniform10 : texture_depth_2d;
@binding( 9 ) @group( 0 ) var nodeUniform11_sampler : sampler;
@binding( 10 ) @group( 0 ) var nodeUniform11 : texture_2d<f32>;
@binding( 11 ) @group( 0 ) var nodeUniform12_sampler : sampler;
@binding( 12 ) @group( 0 ) var nodeUniform12 : texture_2d<f32>;
@binding( 13 ) @group( 0 ) var nodeUniform14_sampler : sampler;
@binding( 14 ) @group( 0 ) var nodeUniform14 : texture_2d<f32>;

struct objectStruct {
	nodeUniform2 : vec2<f32>,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform8 : mat4x4<f32>,
	nodeUniform9 : mat4x4<f32>,
	nodeUniform13 : mat4x4<f32>,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : f32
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
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : StructType1;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : StructType0;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : StructType0;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : StructType0;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : StructType0;
var<private> nodeVar35 : vec4<f32>;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : vec3<f32>;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : vec4<f32>;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : vec4<f32>;
var<private> nodeVar50 : vec4<f32>;
var<private> nodeVar51 : vec4<f32>;
var<private> nodeVar52 : vec4<f32>;
var<private> nodeVar53 : vec4<f32>;
var<private> nodeVar54 : vec4<f32>;
var<private> nodeVar55 : vec4<f32>;
var<private> nodeVar56 : vec4<f32>;
var<private> nodeVar57 : vec4<f32>;
var<private> nodeVar58 : vec4<f32>;
var<private> nodeVar59 : vec4<f32>;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec4<f32>;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : vec4<f32>;
var<private> nodeVar65 : StructType2;
var<private> nodeVar66 : f32;
var<private> nodeVar67 : vec4<f32>;
var<private> nodeVar68 : StructType3;

// codes
fn fn144 ( screenTexel : vec2<i32>, beautySize : vec2<f32>, resolveSize : vec2<f32> ) -> vec2<i32> {

	


	return vec2<i32>( floor( ( ( vec2<f32>( screenTexel ) * beautySize ) / resolveSize ) ) );

}


fn fn34 ( color : vec4<f32> ) -> vec4<f32> {

	var nodeVar0 : vec4<f32>;


	nodeVar0 = select( vec4<f32>( 0.0 ), min( color, vec4<f32>( 65504.0 ) ), ( color > vec4<f32>( 0.0 ) ) );


	return nodeVar0;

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
	nodeVar6 = normalize( ( vec4<f32>( nodeVar5, 0.0 ) * object.nodeUniform4 ).xyz );
	let nodeConst2 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVarying0.x, ( 1.0 - nodeVarying0.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar1 ), 1.0 ) );
	nodeVar7 = ( nodeConst2.xyz / vec3<f32>( nodeConst2.w ) );
	nodeVar8 = ( object.nodeUniform6 * vec4<f32>( nodeVar7, 1.0 ) ).xyz;
	nodeVar9 = textureLoad( nodeUniform7, nodeConst0, u32( 0u ) );
	nodeVar10 = ( nodeVarying0 - ( nodeVar9.xy * vec2<f32>( 0.5, -0.5 ) ) );
	nodeVar11 = ( ( nodeVar10 * object.nodeUniform2 ) - vec2<f32>( 0.5 ) );
	let nodeConst3 = vec2<i32>( floor( nodeVar11 ) );
	let nodeConst4 = ( nodeConst3 + vec2<i32>( 0, 0 ) );
	let nodeConst5 = ( ( vec2<f32>( nodeConst4 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar14 = textureLoad( nodeUniform10, nodeConst4, u32( 0u ) );
	let nodeConst6 = ( object.nodeUniform9 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst5.x, ( 1.0 - nodeConst5.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar14 ), 1.0 ) );
	let nodeConst7 = ( nodeConst6.xyz / vec3<f32>( nodeConst6.w ) );
	nodeVar15 = abs( dot( ( ( object.nodeUniform8 * vec4<f32>( nodeConst7, 1.0 ) ).xyz - nodeVar8 ), nodeVar6 ) );
	nodeVar15 = ( nodeVar15 / abs( nodeConst7.z ) );
	nodeVar17 = textureLoad( nodeUniform11, nodeConst4, u32( 0u ) );
	let nodeConst8 = fract( nodeVar11 );
	nodeVar18 = textureLoad( nodeUniform12, nodeConst4, u32( 0u ) );
	let nodeConst9 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar15 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar18.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform13 ).xyz ), nodeVar6 ) ) );
	let nodeConst10 = ( ( ( 1.0 - nodeConst8.x ) * ( 1.0 - nodeConst8.y ) ) * nodeConst9 );
	nodeVar19 = textureLoad( nodeUniform14, nodeConst4, u32( 0u ) ).x;
	nodeVar16 = StructType0( ( fn34( nodeVar17 ) * vec4<f32>( nodeConst10 ) ), ( nodeVar19 * nodeConst10 ), nodeConst10, nodeConst9 );
	let nodeConst11 = ( nodeConst3 + vec2<i32>( 1, 0 ) );
	let nodeConst12 = ( ( vec2<f32>( nodeConst11 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar20 = textureLoad( nodeUniform10, nodeConst11, u32( 0u ) );
	let nodeConst13 = ( object.nodeUniform9 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst12.x, ( 1.0 - nodeConst12.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar20 ), 1.0 ) );
	let nodeConst14 = ( nodeConst13.xyz / vec3<f32>( nodeConst13.w ) );
	nodeVar21 = abs( dot( ( ( object.nodeUniform8 * vec4<f32>( nodeConst14, 1.0 ) ).xyz - nodeVar8 ), nodeVar6 ) );
	nodeVar21 = ( nodeVar21 / abs( nodeConst14.z ) );
	nodeVar23 = textureLoad( nodeUniform11, nodeConst11, u32( 0u ) );
	nodeVar24 = textureLoad( nodeUniform12, nodeConst11, u32( 0u ) );
	let nodeConst15 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar21 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar24.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform13 ).xyz ), nodeVar6 ) ) );
	let nodeConst16 = ( ( nodeConst8.x * ( 1.0 - nodeConst8.y ) ) * nodeConst15 );
	nodeVar25 = textureLoad( nodeUniform14, nodeConst11, u32( 0u ) ).x;
	nodeVar22 = StructType0( ( fn34( nodeVar23 ) * vec4<f32>( nodeConst16 ) ), ( nodeVar25 * nodeConst16 ), nodeConst16, nodeConst15 );
	let nodeConst17 = ( nodeConst3 + vec2<i32>( 0, 1 ) );
	let nodeConst18 = ( ( vec2<f32>( nodeConst17 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar26 = textureLoad( nodeUniform10, nodeConst17, u32( 0u ) );
	let nodeConst19 = ( object.nodeUniform9 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst18.x, ( 1.0 - nodeConst18.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar26 ), 1.0 ) );
	let nodeConst20 = ( nodeConst19.xyz / vec3<f32>( nodeConst19.w ) );
	nodeVar27 = abs( dot( ( ( object.nodeUniform8 * vec4<f32>( nodeConst20, 1.0 ) ).xyz - nodeVar8 ), nodeVar6 ) );
	nodeVar27 = ( nodeVar27 / abs( nodeConst20.z ) );
	nodeVar29 = textureLoad( nodeUniform11, nodeConst17, u32( 0u ) );
	nodeVar30 = textureLoad( nodeUniform12, nodeConst17, u32( 0u ) );
	let nodeConst21 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar27 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar30.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform13 ).xyz ), nodeVar6 ) ) );
	let nodeConst22 = ( ( ( 1.0 - nodeConst8.x ) * nodeConst8.y ) * nodeConst21 );
	nodeVar31 = textureLoad( nodeUniform14, nodeConst17, u32( 0u ) ).x;
	nodeVar28 = StructType0( ( fn34( nodeVar29 ) * vec4<f32>( nodeConst22 ) ), ( nodeVar31 * nodeConst22 ), nodeConst22, nodeConst21 );
	let nodeConst23 = ( nodeConst3 + vec2<i32>( 1, 1 ) );
	let nodeConst24 = ( ( vec2<f32>( nodeConst23 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform2 );
	nodeVar32 = textureLoad( nodeUniform10, nodeConst23, u32( 0u ) );
	let nodeConst25 = ( object.nodeUniform9 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst24.x, ( 1.0 - nodeConst24.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar32 ), 1.0 ) );
	let nodeConst26 = ( nodeConst25.xyz / vec3<f32>( nodeConst25.w ) );
	nodeVar33 = abs( dot( ( ( object.nodeUniform8 * vec4<f32>( nodeConst26, 1.0 ) ).xyz - nodeVar8 ), nodeVar6 ) );
	nodeVar33 = ( nodeVar33 / abs( nodeConst26.z ) );
	nodeVar35 = textureLoad( nodeUniform11, nodeConst23, u32( 0u ) );
	nodeVar36 = textureLoad( nodeUniform12, nodeConst23, u32( 0u ) );
	let nodeConst27 = ( ( 1.0 - smoothstep( 0.0, 0.01, nodeVar33 ) ) * smoothstep( 0.95, 0.999, dot( normalize( ( vec4<f32>( ( ( nodeVar36.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform13 ).xyz ), nodeVar6 ) ) );
	let nodeConst28 = ( ( nodeConst8.x * nodeConst8.y ) * nodeConst27 );
	nodeVar37 = textureLoad( nodeUniform14, nodeConst23, u32( 0u ) ).x;
	nodeVar34 = StructType0( ( fn34( nodeVar35 ) * vec4<f32>( nodeConst28 ) ), ( nodeVar37 * nodeConst28 ), nodeConst28, nodeConst27 );
	let nodeConst29 = ( ( ( nodeVar16.weight + nodeVar22.weight ) + nodeVar28.weight ) + nodeVar34.weight );
	let nodeConst30 = ( nodeConst29 > 0.01 );

	if ( nodeConst30 ) {

		nodeVar13 = ( ( ( ( nodeVar16.color + nodeVar22.color ) + nodeVar28.color ) + nodeVar34.color ) / vec4<f32>( nodeConst29 ) );

	} else {

		nodeVar13 = nodeVar3;

	}


	if ( nodeConst30 ) {

		nodeVar38 = ( ( ( ( nodeVar16.frameWeight + nodeVar22.frameWeight ) + nodeVar28.frameWeight ) + nodeVar34.frameWeight ) / nodeConst29 );

	} else {

		nodeVar38 = 1.0;

	}

	nodeVar12 = StructType1( nodeVar13, nodeVar38, max( max( nodeVar16.confidence, nodeVar22.confidence ), max( nodeVar28.confidence, nodeVar34.confidence ) ), min( min( nodeVar16.confidence, nodeVar22.confidence ), min( nodeVar28.confidence, nodeVar34.confidence ) ) );
	nodeVar39 = nodeVar12.color;
	nodeVar40 = nodeVar12.frameWeight;
	nodeVar41 = 1.0;
	nodeVar42 = 0.0;
	let nodeConst31 = fn147( nodeVar10, object.nodeUniform2 );
	nodeVar41 = ( nodeVar41 * pow( nodeConst31, 2.0 ) );
	nodeVar43 = nodeVar39.xyz;
	let nodeConst32 = ( ( ( dot( nodeVar43, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 );
	let nodeConst33 = ( nodeVar43 / vec3<f32>( nodeConst32 ) );
	let nodeConst34 = ( nodeVar3.xyz / vec3<f32>( ( ( ( dot( nodeVar3.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst35 = vec4<f32>( vec3<f32>( dot( nodeConst34, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst34, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst34, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar3.w );
	nodeVar44 = nodeConst35;
	nodeVar45 = ( nodeConst35 * nodeConst35 );
	nodeVar46 = 0.0;
	nodeVar47 = 0.0;
	nodeVar48 = 0.0;
	nodeVar49 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( -1, -1 ) ), u32( 0u ) );
	nodeVar50 = fn34( nodeVar49 );
	let nodeConst36 = ( nodeVar50.xyz / vec3<f32>( ( ( ( dot( nodeVar50.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst37 = vec4<f32>( vec3<f32>( dot( nodeConst36, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst36, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst36, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar50.w );
	nodeVar44 = ( nodeVar44 + nodeConst37 );
	nodeVar45 = ( nodeVar45 + ( nodeConst37 * nodeConst37 ) );
	nodeVar51 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( -1, 1 ) ), u32( 0u ) );
	nodeVar52 = fn34( nodeVar51 );
	let nodeConst38 = ( nodeVar52.xyz / vec3<f32>( ( ( ( dot( nodeVar52.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst39 = vec4<f32>( vec3<f32>( dot( nodeConst38, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst38, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst38, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar52.w );
	nodeVar44 = ( nodeVar44 + nodeConst39 );
	nodeVar45 = ( nodeVar45 + ( nodeConst39 * nodeConst39 ) );
	nodeVar53 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 1, -1 ) ), u32( 0u ) );
	nodeVar54 = fn34( nodeVar53 );
	let nodeConst40 = ( nodeVar54.xyz / vec3<f32>( ( ( ( dot( nodeVar54.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst41 = vec4<f32>( vec3<f32>( dot( nodeConst40, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst40, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst40, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar54.w );
	nodeVar44 = ( nodeVar44 + nodeConst41 );
	nodeVar45 = ( nodeVar45 + ( nodeConst41 * nodeConst41 ) );
	nodeVar55 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 1, 1 ) ), u32( 0u ) );
	nodeVar56 = fn34( nodeVar55 );
	let nodeConst42 = ( nodeVar56.xyz / vec3<f32>( ( ( ( dot( nodeVar56.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst43 = vec4<f32>( vec3<f32>( dot( nodeConst42, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst42, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst42, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar56.w );
	nodeVar44 = ( nodeVar44 + nodeConst43 );
	nodeVar45 = ( nodeVar45 + ( nodeConst43 * nodeConst43 ) );
	nodeVar57 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 1, 0 ) ), u32( 0u ) );
	nodeVar58 = fn34( nodeVar57 );
	let nodeConst44 = ( nodeVar58.xyz / vec3<f32>( ( ( ( dot( nodeVar58.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst45 = vec4<f32>( vec3<f32>( dot( nodeConst44, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst44, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst44, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar58.w );
	nodeVar44 = ( nodeVar44 + nodeConst45 );
	nodeVar45 = ( nodeVar45 + ( nodeConst45 * nodeConst45 ) );
	nodeVar59 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 0, -1 ) ), u32( 0u ) );
	nodeVar60 = fn34( nodeVar59 );
	let nodeConst46 = ( nodeVar60.xyz / vec3<f32>( ( ( ( dot( nodeVar60.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst47 = vec4<f32>( vec3<f32>( dot( nodeConst46, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst46, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst46, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar60.w );
	nodeVar44 = ( nodeVar44 + nodeConst47 );
	nodeVar45 = ( nodeVar45 + ( nodeConst47 * nodeConst47 ) );
	nodeVar61 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( 0, 1 ) ), u32( 0u ) );
	nodeVar62 = fn34( nodeVar61 );
	let nodeConst48 = ( nodeVar62.xyz / vec3<f32>( ( ( ( dot( nodeVar62.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst49 = vec4<f32>( vec3<f32>( dot( nodeConst48, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst48, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst48, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar62.w );
	nodeVar44 = ( nodeVar44 + nodeConst49 );
	nodeVar45 = ( nodeVar45 + ( nodeConst49 * nodeConst49 ) );
	nodeVar63 = textureLoad( nodeUniform1, ( nodeConst1 + vec2<i32>( -1, 0 ) ), u32( 0u ) );
	nodeVar64 = fn34( nodeVar63 );
	let nodeConst50 = ( nodeVar64.xyz / vec3<f32>( ( ( ( dot( nodeVar64.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * object.nodeUniform15 ) * 10.0 ) + 1.0 ) ) );
	let nodeConst51 = vec4<f32>( vec3<f32>( dot( nodeConst50, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst50, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst50, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar64.w );
	nodeVar44 = ( nodeVar44 + nodeConst51 );
	nodeVar45 = ( nodeVar45 + ( nodeConst51 * nodeConst51 ) );
	let nodeConst52 = ( nodeVar44 / vec4<f32>( 9.0 ) );

	if ( ( nodeVar47 < 0.5 ) ) {

		nodeVar66 = 10000.0;

	} else {

		nodeVar66 = ( nodeVar46 / max( nodeVar47, 0.0001 ) );

	}

	nodeVar65 = StructType2( nodeConst52, sqrt( max( ( ( nodeVar45 / vec4<f32>( 9.0 ) ) - ( nodeConst52 * nodeConst52 ) ), vec4<f32>( 0.0 ) ) ), nodeVar66, ( 1.0 - ( nodeVar47 / 9.0 ) ), max( sqrt( ( nodeVar48 / max( nodeVar47, 1.0 ) ) ), 0.001 ) );
	let nodeConst53 = clamp( ( length( ( ( nodeVarying0 - nodeVar10 ) * object.nodeUniform2 ) ) / 128.0 ), 0.0, 1.0 );
	let nodeConst54 = ( 1.0 - nodeConst53 );
	let nodeConst55 = ( nodeVar65.stdColor * vec4<f32>( mix( 0.5, 1.0, ( nodeConst54 * nodeConst54 ) ) ) );
	let nodeConst56 = fn146( vec4<f32>( vec3<f32>( dot( nodeConst33, vec3<f32>( 0.25, 0.5, 0.25 ) ), dot( nodeConst33, vec3<f32>( 0.5, 0.0, -0.5 ) ), dot( nodeConst33, vec3<f32>( -0.25, 0.5, -0.25 ) ) ), nodeVar39.w ), ( nodeVar65.mean - nodeConst55 ), ( nodeVar65.mean + nodeConst55 ) );
	nodeVar67 = vec4<f32>( ( vec3<f32>( ( ( nodeConst56.xyz.x + nodeConst56.xyz.y ) - nodeConst56.xyz.z ), ( nodeConst56.xyz.x + nodeConst56.xyz.z ), ( ( nodeConst56.xyz.x - nodeConst56.xyz.y ) - nodeConst56.xyz.z ) ) * vec3<f32>( nodeConst32 ) ), nodeConst56.w );
	let nodeConst57 = ( ( object.nodeUniform16 * max( min( ( nodeConst53 * 10.0 ), 1.0 ), 0.25 ) ) * ( 1.0 + clamp( ( ( 1.0 - nodeConst31 ) + ( 1.0 - nodeVar42 ) ), 0.0, 1.0 ) ) );
	nodeVar39 = mix( nodeVar39, nodeVar67, nodeConst57 );
	nodeVar41 = ( nodeVar41 * exp( ( - ( ( length( ( nodeVar39.xyz - nodeVar67.xyz ) ) * nodeConst57 ) * 30.0 ) ) ) );
	nodeVar41 = ( nodeVar41 * mix( 1.0, ( ( nodeVar42 * 0.05 ) + 0.95 ), clamp( ( nodeConst53 * 100.0 ), 0.0, 1.0 ) ) );

	if ( ( nodeVar41 < 0.000001 ) ) {

		nodeVar39 = nodeVar3;
		

	}

	nodeVar68 = StructType3( nodeVar39, ( 1.0 / min( ( ( ( 1.0 / max( nodeVar40, 0.000001 ) ) * nodeVar41 ) + 1.0 ), object.nodeUniform17 ) ) );
	output.m0 = nodeVar68.color;
	output.m1 = nodeVar68.frameWeight;

	// result

	return output;

}
