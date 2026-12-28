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
@binding( 1 ) @group( 1 ) var nodeUniform12_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform12 : texture_3d<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform6 : mat3x3<f32>,
	nodeUniform8 : vec3<f32>,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : vec3<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform13 : f32,
	nodeUniform11 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> lightProbeIrradiance : vec3<f32>;
var<private> lightProbePriority : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	EmissiveColor = ( object.nodeUniform2 * vec3<f32>( object.nodeUniform3 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	lightProbeIrradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	lightProbePriority = ( - 1000000.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst0 = ( ( object.nodeUniform8 - object.nodeUniform9 ) / object.nodeUniform10 );
	let nodeConst1 = ( v_positionWorld + ( ( ( normalWorld * nodeConst0 ) * vec3<f32>( 0.5 ) ) * step( vec3<f32>( 1.5 ), object.nodeUniform10 ) ) );
	let nodeConst2 = ( nodeConst0 * vec3<f32>( 0.01 ) );

	if ( ( ( all( ( nodeConst1 >= ( object.nodeUniform9 - nodeConst2 ) ) ) && all( ( nodeConst1 <= ( object.nodeUniform8 + nodeConst2 ) ) ) ) && ( render.nodeUniform11 >= lightProbePriority ) ) ) {

		let nodeConst3 = ( object.nodeUniform8 - object.nodeUniform9 );
		let nodeConst4 = ( vec3<f32>( 0.5, 0.5, 0.5 ) / object.nodeUniform10 );
		let nodeConst5 = clamp( ( ( ( v_positionWorld + ( ( normalWorld * ( nodeConst3 / object.nodeUniform10 ) ) * vec3<f32>( 0.5 ) ) ) - object.nodeUniform9 ) / nodeConst3 ), nodeConst4, ( vec3<f32>( 1.0 ) - nodeConst4 ) );
		let nodeConst6 = ( ( nodeConst5.z * object.nodeUniform10.z ) + 1.0 );
		let nodeConst7 = ( object.nodeUniform10.z + 2.0 );
		let nodeConst8 = ( nodeConst7 * 7.0 );
		nodeVar0 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, vec3<f32>( nodeConst5.xy, ( ( nodeConst6 + ( nodeConst7 * 0.0 ) ) / nodeConst8 ) ), 0.0 );
		nodeVar1 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, vec3<f32>( nodeConst5.xy, ( ( nodeConst6 + ( nodeConst7 * 1.0 ) ) / nodeConst8 ) ), 0.0 );
		nodeVar2 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, vec3<f32>( nodeConst5.xy, ( ( nodeConst6 + ( nodeConst7 * 2.0 ) ) / nodeConst8 ) ), 0.0 );
		nodeVar3 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, vec3<f32>( nodeConst5.xy, ( ( nodeConst6 + ( nodeConst7 * 3.0 ) ) / nodeConst8 ) ), 0.0 );
		nodeVar4 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, vec3<f32>( nodeConst5.xy, ( ( nodeConst6 + ( nodeConst7 * 4.0 ) ) / nodeConst8 ) ), 0.0 );
		nodeVar5 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, vec3<f32>( nodeConst5.xy, ( ( nodeConst6 + ( nodeConst7 * 5.0 ) ) / nodeConst8 ) ), 0.0 );
		nodeVar6 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, vec3<f32>( nodeConst5.xy, ( ( nodeConst6 + ( nodeConst7 * 6.0 ) ) / nodeConst8 ) ), 0.0 );
		let nodeConst9 = array< vec3<f32>, 9 >( nodeVar0.xyz, vec3<f32>( nodeVar0.w, nodeVar1.xy ), vec3<f32>( nodeVar1.zw, nodeVar2.x ), nodeVar2.yzw, nodeVar3.xyz, vec3<f32>( nodeVar3.w, nodeVar4.xy ), vec3<f32>( nodeVar4.zw, nodeVar5.x ), nodeVar5.yzw, nodeVar6.xyz );
		let nodeConst10 = ( max( ( ( ( ( ( ( ( ( ( nodeConst9[ 0u ] * vec3<f32>( 0.886227 ) ) + ( ( nodeConst9[ 1u ] * vec3<f32>( 1.023328 ) ) * vec3<f32>( normalWorld.y ) ) ) + ( ( nodeConst9[ 2u ] * vec3<f32>( 1.023328 ) ) * vec3<f32>( normalWorld.z ) ) ) + ( ( nodeConst9[ 3u ] * vec3<f32>( 1.023328 ) ) * vec3<f32>( normalWorld.x ) ) ) + ( ( ( nodeConst9[ 4u ] * vec3<f32>( 0.858086 ) ) * vec3<f32>( normalWorld.x ) ) * vec3<f32>( normalWorld.y ) ) ) + ( ( ( nodeConst9[ 5u ] * vec3<f32>( 0.858086 ) ) * vec3<f32>( normalWorld.y ) ) * vec3<f32>( normalWorld.z ) ) ) + ( nodeConst9[ 6u ] * vec3<f32>( ( ( ( normalWorld.z * normalWorld.z ) * 0.743125 ) - 0.247708 ) ) ) ) + ( ( ( nodeConst9[ 7u ] * vec3<f32>( 0.858086 ) ) * vec3<f32>( normalWorld.x ) ) * vec3<f32>( normalWorld.z ) ) ) + ( ( nodeConst9[ 8u ] * vec3<f32>( 0.429043 ) ) * vec3<f32>( ( ( normalWorld.x * normalWorld.x ) - ( normalWorld.y * normalWorld.y ) ) ) ) ), vec3<f32>( 0.0, 0.0, 0.0 ) ) * vec3<f32>( render.nodeUniform13 ) );
		lightProbeIrradiance = nodeConst10;
		lightProbePriority = render.nodeUniform11;
		

	}

	irradiance = ( irradiance + lightProbeIrradiance );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
