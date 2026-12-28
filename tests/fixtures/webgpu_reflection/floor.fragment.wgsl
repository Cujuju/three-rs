// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: vec4<f32>
};
var<private> output : OutputStruct;

// uniforms
@binding( 0 ) @group( 1 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform0 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform4_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform6_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform6 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform10_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform10 : texture_2d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform20_sampler : sampler_comparison;
@binding( 10 ) @group( 1 ) var nodeUniform20 : texture_depth_2d;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform8 : mat4x4<f32>,
	nodeUniform9 : mat3x3<f32>,
	nodeUniform11 : mat3x3<f32>,
	nodeUniform12 : vec2<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform5 : vec2<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform16 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform15 : vec3<f32>,
	nodeUniform24 : vec3<f32>,
	nodeUniform25 : vec3<f32>,
	nodeUniform17 : mat4x4<f32>,
	nodeUniform18 : f32,
	nodeUniform19 : f32,
	nodeUniform21 : f32,
	nodeUniform22 : vec2<f32>,
	nodeUniform23 : f32,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : f32,
	nodeUniform29 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> Shininess : f32;
var<private> SpecularColor : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> Output : vec4<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> nodeVar4 : f32;
var<private> tangentViewFrame : vec3<f32>;
var<private> NORMAL_tangentView : vec3<f32>;
var<private> bitangentViewFrame : vec3<f32>;
var<private> NORMAL_bitangentView : vec3<f32>;
var<private> NORMAL_TBNViewMatrix : mat3x3<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> normalView : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> nodeVar6 : f32;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> directSpecular : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> nodeVar13 : vec4<f32>;

// codes
fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn35 ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

}




@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) v_positionViewDirection : vec3<f32>,
	@location( 3 ) v_positionWorld : vec3<f32>,
	@location( 4 ) nodeVarying6 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( nodeVarying6 * vec2<f32>( 15.0 ) );
	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, nodeConst0 );
	DiffuseColor = nodeVar0;
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	Shininess = max( object.nodeUniform2, 0.0001 );
	SpecularColor = object.nodeUniform3;
	nodeVar1 = ( fragCoord.xy / render.nodeUniform5 );
	nodeVar2 = textureSample( nodeUniform6, nodeUniform6_sampler, nodeConst0 );
	nodeVar3 = textureSample( nodeUniform4, nodeUniform4_sampler, ( vec2<f32>( 1.0 - nodeVar1.x, nodeVar1.y ) + ( ( ( nodeVar2.xy * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ) * vec2<f32>( 0.02 ) ) ) );
	EmissiveColor = ( nodeVar3 * vec4<f32>( 0.25 ) ).xyz;
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	let nodeConst1 = cross( - dpdy( v_positionView ), NORMAL_normalView );
	let nodeConst2 = dpdx( nodeVarying6 );
	let nodeConst3 = cross( NORMAL_normalView, dpdx( v_positionView ) );
	let nodeConst4 = - dpdy( nodeVarying6 );
	let nodeConst5 = ( ( nodeConst1 * vec3<f32>( nodeConst2.x ) ) + ( nodeConst3 * vec3<f32>( nodeConst4.x ) ) );
	let nodeConst6 = ( ( nodeConst1 * vec3<f32>( nodeConst2.y ) ) + ( nodeConst3 * vec3<f32>( nodeConst4.y ) ) );
	let nodeConst7 = max( dot( nodeConst5, nodeConst5 ), dot( nodeConst6, nodeConst6 ) );

	if ( ( nodeConst7 == 0.0 ) ) {

		nodeVar4 = 0.0;

	} else {

		nodeVar4 = inverseSqrt( nodeConst7 );

	}

	tangentViewFrame = ( nodeConst5 * vec3<f32>( nodeVar4 ) );
	NORMAL_tangentView = tangentViewFrame;
	bitangentViewFrame = ( nodeConst6 * vec3<f32>( nodeVar4 ) );
	NORMAL_bitangentView = bitangentViewFrame;
	NORMAL_TBNViewMatrix = mat3x3<f32>( NORMAL_tangentView, NORMAL_bitangentView, NORMAL_normalView );
	nodeVar5 = textureSample( nodeUniform10, nodeUniform10_sampler, ( object.nodeUniform11 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	let nodeConst8 = ( ( nodeVar5 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) );
	normalView = normalize( ( NORMAL_TBNViewMatrix * vec3<f32>( ( nodeConst8.xy * object.nodeUniform12 ), nodeConst8.z ) ) );
	let nodeConst9 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform14 - render.nodeUniform15 ), 0.0 ) ).xyz );
	shadowPositionWorld = v_positionWorld;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst10 = ( render.nodeUniform17 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform18 ) ) ), 1.0 ) );
	let nodeConst11 = ( nodeConst10.xyz / vec3<f32>( nodeConst10.w ) );
	let nodeConst12 = vec3<f32>( nodeConst11.x, ( 1.0 - nodeConst11.y ), ( nodeConst11.z + render.nodeUniform19 ) );

	if ( ( ( ( ( ( nodeConst12.x >= 0.0 ) && ( nodeConst12.x <= 1.0 ) ) && ( nodeConst12.y >= 0.0 ) ) && ( nodeConst12.y <= 1.0 ) ) && ( nodeConst12.z <= 1.0 ) ) ) {

		let nodeConst13 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst14 = ( vec2<f32>( render.nodeUniform21 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform22 ) );
		let nodeConst15 = ( nodeConst12.xy + ( fn35( 0, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar7 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst15, nodeConst12.z );
		let nodeConst16 = ( nodeConst12.xy + ( fn35( 1, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar8 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst16, nodeConst12.z );
		let nodeConst17 = ( nodeConst12.xy + ( fn35( 2, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar9 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst17, nodeConst12.z );
		let nodeConst18 = ( nodeConst12.xy + ( fn35( 3, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar10 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst18, nodeConst12.z );
		let nodeConst19 = ( nodeConst12.xy + ( fn35( 4, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar11 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst19, nodeConst12.z );
		nodeVar6 = ( ( ( ( ( nodeVar7 + nodeVar8 ) + nodeVar9 ) + nodeVar10 ) + nodeVar11 ) * 0.2 );

	} else {

		nodeVar6 = 1.0;

	}

	nodeVar12 = mix( 1.0, nodeVar6, render.nodeUniform23 );
	let nodeConst20 = ( vec3<f32>( clamp( dot( normalView, nodeConst9 ), 0.0, 1.0 ) ) * ( render.nodeUniform16 * vec3<f32>( nodeVar12 ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst20 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst21 = normalize( ( nodeConst9 + positionViewDirection ) );
	let nodeConst22 = clamp( dot( positionViewDirection, nodeConst21 ), 0.0, 1.0 );
	let nodeConst23 = exp2( ( ( ( nodeConst22 * -5.55473 ) - 6.98316 ) * nodeConst22 ) );
	directSpecular = ( directSpecular + ( ( nodeConst20 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst23 ) ) ) + vec3<f32>( ( 1.0 * nodeConst23 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst21 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	let nodeConst24 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform24 - render.nodeUniform25 ), 0.0 ) ).xyz );
	let nodeConst25 = ( vec3<f32>( clamp( dot( normalView, nodeConst24 ), 0.0, 1.0 ) ) * render.nodeUniform26 );
	directDiffuse = ( directDiffuse + ( nodeConst25 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	let nodeConst26 = normalize( ( nodeConst24 + positionViewDirection ) );
	let nodeConst27 = clamp( dot( positionViewDirection, nodeConst26 ), 0.0, 1.0 );
	let nodeConst28 = exp2( ( ( ( nodeConst27 * -5.55473 ) - 6.98316 ) * nodeConst27 ) );
	directSpecular = ( directSpecular + ( ( nodeConst25 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst28 ) ) ) + vec3<f32>( ( 1.0 * nodeConst28 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst26 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	Output = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	nodeVar13 = vec4<f32>( mix( Output.xyz, render.nodeUniform27, smoothstep( render.nodeUniform28, render.nodeUniform29, ( - v_positionView.z ) ) ), Output.w );
	let nodeConst29 = nodeVar13;
	Output = nodeConst29;

	// result

	output.color = nodeConst29;

	return output;

}
