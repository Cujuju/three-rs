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
@binding( 0 ) @group( 1 ) var nodeUniform1_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform1 : texture_2d<f32>;
@binding( 2 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 3 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform12_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform12 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform13_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform13 : texture_cube<f32>;

struct renderStruct {
	nodeUniform0 : vec2<f32>,
	nodeUniform3 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraWorldMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform4 : f32,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : mat3x3<f32>,
	nodeUniform10 : vec3<f32>,
	nodeUniform11 : f32,
	nodeUniform14 : mat4x4<f32>,
	nodeUniform16 : f32,
	nodeUniform17 : f32
};
@binding( 4 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> Metalness : f32;
var<private> Roughness : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> SpecularColor : vec3<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec3<f32>;
var<private> nodeVar14 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn126 ( specularColor : vec3<f32>, specularF90 : f32, dfg : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( ( specularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( specularF90 * dfg.y ) ) );
	let nodeConst1 = ( specularColor + ( ( vec3<f32>( 1.0 ) - specularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst2 = ( 1.0 - ( dfg.x + dfg.y ) );

	return ( nodeConst0 + ( ( ( nodeConst0 * nodeConst1 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst2 ) * nodeConst1 ) ) ) * vec3<f32>( nodeConst2 ) ) );

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) nodeVarying5 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = ( fragCoord.xy / render.nodeUniform0 );
	let nodeConst0 = vec2<f32>( 1.0 - nodeVar0.x, nodeVar0.y );
	nodeVar1 = textureSample( nodeUniform2, nodeUniform2_sampler, ( ( nodeVarying5 * vec2<f32>( 10.0 ) ) + vec2<f32>( ( render.nodeUniform3 * 0.1 ), 0.0 ) ) );
	let nodeConst1 = clamp( ( nodeVar1.x * 2.0 ), 0.0, 1.0 );
	let nodeConst2 = ( ( nodeConst1 * 0.9 ) * object.nodeUniform4 );
	let nodeConst3 = vec4<f32>( vec2<f32>( textureDimensions( nodeUniform1, i32( nodeConst2 ) ) ), vec2<f32>( textureDimensions( nodeUniform1, i32( ( nodeConst2 + 1.0 ) ) ) ) );
	let nodeConst4 = ( ( vec4<f32>( vec3<f32>( nodeConst0, 0.0 ), 1.0 ).xyxy * nodeConst3 ) + vec4<f32>( 0.5 ) );
	let nodeConst5 = fract( nodeConst4 );
	let nodeConst6 = ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst5 * ( nodeConst5 * ( ( vec4<f32>( 3.0 ) * nodeConst5 ) - vec4<f32>( 6.0 ) ) ) ) + vec4<f32>( 4.0 ) ) );
	let nodeConst7 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst5 * ( ( nodeConst5 * ( ( - nodeConst5 ) + vec4<f32>( 3.0 ) ) ) - vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst6 );
	let nodeConst8 = floor( nodeConst4 );
	let nodeConst9 = ( vec4<f32>( 1.0 ) / nodeConst3 );
	let nodeConst10 = ( ( ( nodeConst8 + ( vec4<f32>( -1.0 ) + ( nodeConst6 / nodeConst7 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst9 );
	let nodeConst11 = floor( nodeConst2 );
	nodeVar2 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, nodeConst10.xy, nodeConst11 );
	let nodeConst12 = ( vec4<f32>( 0.16666666666666666 ) * pow( nodeConst5, vec4<f32>( 3.0 ) ) );
	let nodeConst13 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst5 * ( ( nodeConst5 * ( ( vec4<f32>( -3.0 ) * nodeConst5 ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst12 );
	let nodeConst14 = ( ( ( nodeConst8 + ( vec4<f32>( 1.0 ) + ( nodeConst12 / nodeConst13 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst9 );
	nodeVar3 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, vec2<f32>( nodeConst14.xy.x, nodeConst10.xy.y ), nodeConst11 );
	nodeVar4 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, vec2<f32>( nodeConst10.xy.x, nodeConst14.xy.y ), nodeConst11 );
	nodeVar5 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, nodeConst14.xy, nodeConst11 );
	let nodeConst15 = ceil( nodeConst2 );
	nodeVar6 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, nodeConst10.zw, nodeConst15 );
	nodeVar7 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, vec2<f32>( nodeConst14.zw.x, nodeConst10.zw.y ), nodeConst15 );
	nodeVar8 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, vec2<f32>( nodeConst10.zw.x, nodeConst14.zw.y ), nodeConst15 );
	nodeVar9 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, nodeConst14.zw, nodeConst15 );
	DiffuseColor = vec4<f32>( mix( ( ( vec4<f32>( nodeConst7.xy.y ) * ( ( vec4<f32>( nodeConst7.xy.x ) * nodeVar2 ) + ( vec4<f32>( nodeConst13.xy.x ) * nodeVar3 ) ) ) + ( vec4<f32>( nodeConst13.xy.y ) * ( ( vec4<f32>( nodeConst7.xy.x ) * nodeVar4 ) + ( vec4<f32>( nodeConst13.xy.x ) * nodeVar5 ) ) ) ), ( ( vec4<f32>( nodeConst7.zw.y ) * ( ( vec4<f32>( nodeConst7.zw.x ) * nodeVar6 ) + ( vec4<f32>( nodeConst13.zw.x ) * nodeVar7 ) ) ) + ( vec4<f32>( nodeConst13.zw.y ) * ( ( vec4<f32>( nodeConst7.zw.x ) * nodeVar8 ) + ( vec4<f32>( nodeConst13.zw.x ) * nodeVar9 ) ) ) ), fract( nodeConst2 ) ).xyz, ( 1.0 - smoothstep( 7.0, 25.0, ( - v_positionView.z ) ) ) );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform7 );
	Metalness = object.nodeUniform8;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst16 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( ( nodeConst1 * 0.2 ), 0.045 ) + max( max( nodeConst16.x, nodeConst16.y ), nodeConst16.z ) ), 1.0 );
	SpecularColor = vec3<f32>( 0.04, 0.04, 0.04 );
	SpecularColorBlended = mix( vec3<f32>( 0.04, 0.04, 0.04 ), DiffuseColor.xyz, Metalness );
	SpecularF90 = 1.0;
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform8 ) ) );
	EmissiveColor = ( object.nodeUniform10 * vec3<f32>( object.nodeUniform11 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst17 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar10 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, nodeConst17, 0.0 ).xy;
	let dfg = nodeVar10;
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst18 = normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), normalView ), normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) ), 0.0 ) ).xyz );
	let nodeConst19 = ( object.nodeUniform14 * vec4<f32>( nodeConst18, 1.0 ) );
	let nodeConst20 = clamp( Roughness, 0.0, 1.0 );
	nodeVar11 = textureSampleLevel( nodeUniform13, nodeUniform13_sampler, vec3<f32>( ( - nodeConst19.x ), nodeConst19.yz ), ( ( object.nodeUniform16 * nodeConst20 ) * ( 2.0 - nodeConst20 ) ) );
	radiance = ( radiance + ( nodeVar11.xyz * vec3<f32>( object.nodeUniform17 ) ) );
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst21 = ( object.nodeUniform14 * vec4<f32>( normalWorld, 1.0 ) );
	let nodeConst22 = clamp( 1.0, 0.0, 1.0 );
	nodeVar12 = textureSampleLevel( nodeUniform13, nodeUniform13_sampler, vec3<f32>( ( - nodeConst21.x ), nodeConst21.yz ), ( ( object.nodeUniform16 * nodeConst22 ) * ( 2.0 - nodeConst22 ) ) );
	irradiance = ( irradiance + ( ( nodeVar12.xyz * vec3<f32>( 3.141592653589793 ) ) * vec3<f32>( object.nodeUniform17 ) ) );
	nodeVar13 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar13 );
	nodeVar14 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar14 );
	let nodeConst23 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst23 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst23 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst23 ) ), vec3<f32>( nodeConst23 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
