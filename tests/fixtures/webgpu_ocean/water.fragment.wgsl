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
@binding( 1 ) @group( 1 ) var nodeUniform4_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform8_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform8 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : f32,
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform11 : f32,
	nodeUniform12 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform9 : vec2<f32>,
	nodeUniform3 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( v_positionWorld.xz * vec2<f32>( object.nodeUniform2 ) );
	nodeVar0 = ( ( nodeConst0 * vec2<f32>( 0.009708737864077669 ) ) + ( vec2<f32>( render.nodeUniform3 ) * vec2<f32>( 0.058823529411764705, 0.034482758620689655 ) ) );
	nodeVar1 = ( ( nodeConst0 * vec2<f32>( 0.009345794392523364 ) ) - ( vec2<f32>( render.nodeUniform3 ) * vec2<f32>( -0.05263157894736842, 0.03225806451612903 ) ) );
	nodeVar2 = ( ( nodeConst0 * vec2<f32>( 0.00011227124733355787, 0.00010200958890135672 ) ) + ( vec2<f32>( render.nodeUniform3 ) * vec2<f32>( 0.009900990099009901, 0.010309278350515464 ) ) );
	nodeVar3 = ( ( nodeConst0 * vec2<f32>( 0.0009165902841429881, 0.0009737098344693282 ) ) - ( vec2<f32>( render.nodeUniform3 ) * vec2<f32>( 0.009174311926605505, -0.008849557522123894 ) ) );
	nodeVar4 = textureSample( nodeUniform4, nodeUniform4_sampler, nodeVar0 );
	nodeVar5 = textureSample( nodeUniform4, nodeUniform4_sampler, nodeVar1 );
	nodeVar6 = textureSample( nodeUniform4, nodeUniform4_sampler, nodeVar2 );
	nodeVar7 = textureSample( nodeUniform4, nodeUniform4_sampler, nodeVar3 );
	let nodeConst1 = normalize( ( ( ( ( ( ( nodeVar4 + nodeVar5 ) + nodeVar6 ) + nodeVar7 ) * vec4<f32>( 0.5 ) ) - vec4<f32>( 1.0 ) ).xzy * vec3<f32>( 1.5, 1.0, 1.5 ) ) );
	let nodeConst2 = ( render.cameraPosition - v_positionWorld );
	let nodeConst3 = inverseSqrt( dot( nodeConst2, nodeConst2 ) );
	let nodeConst4 = ( nodeConst2 * vec3<f32>( nodeConst3 ) );
	let nodeConst5 = max( dot( nodeConst4, nodeConst1 ), 0.0 );
	nodeVar8 = ( fragCoord.xy / render.nodeUniform9 );
	let nodeConst6 = vec2<f32>( render.cameraViewMatrix[ 0u ].x, render.cameraViewMatrix[ 2u ].x );
	let nodeConst7 = vec2<f32>( ( ( nodeConst1.x * nodeConst6.x ) + ( nodeConst1.z * nodeConst6.y ) ), ( ( nodeConst1.z * nodeConst6.x ) - ( nodeConst1.x * nodeConst6.y ) ) );
	nodeVar9 = textureSample( nodeUniform8, nodeUniform8_sampler, ( vec2<f32>( 1.0 - nodeVar8.x, nodeVar8.y ) + ( ( vec2<f32>( ( - nodeConst7.x ), nodeConst7.y ) * vec2<f32>( ( 0.001 + nodeConst3 ) ) ) * vec2<f32>( object.nodeUniform11 ) ) ) );
	let nodeConst8 = ( 1.0 - nodeConst5 );
	let nodeConst9 = ( nodeConst8 * nodeConst8 );
	DiffuseColor = vec4<f32>( mix( ( ( ( ( vec3<f32>( max( dot( object.nodeUniform0, nodeConst1 ), 0.0 ) ) * object.nodeUniform5 ) * vec3<f32>( 0.5 ) ) * vec3<f32>( 0.3 ) ) + ( object.nodeUniform6 * vec3<f32>( nodeConst5 ) ) ), ( nodeVar9.xyz + ( ( vec3<f32>( pow( max( 0.0, dot( nodeConst4, reflect( ( - object.nodeUniform0 ), nodeConst1 ) ) ), 100.0 ) ) * object.nodeUniform5 ) * vec3<f32>( 2.0 ) ) ), ( 0.02 + ( 0.98 * ( ( nodeConst9 * nodeConst9 ) * nodeConst8 ) ) ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform12 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
