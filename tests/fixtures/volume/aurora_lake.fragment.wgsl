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
@binding( 2 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 3 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;

struct renderStruct {
	nodeUniform1 : vec2<f32>,
	nodeUniform4 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform3 : mat4x4<f32>,
	nodeUniform6 : f32
};
@binding( 4 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = ( fragCoord.xy / render.nodeUniform1 );
	nodeVar1 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, ( ( v_positionWorld.xz * vec2<f32>( 0.03 ) ) + vec2<f32>( ( render.nodeUniform4 * 0.006 ) ) ), 0.0 );
	nodeVar2 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, ( ( v_positionWorld.xz * vec2<f32>( 0.11 ) ) - vec2<f32>( ( render.nodeUniform4 * 0.01 ) ) ), 0.0 );
	nodeVar3 = textureSample( nodeUniform0, nodeUniform0_sampler, ( vec2<f32>( 1.0 - nodeVar0.x, nodeVar0.y ) + ( ( ( nodeVar1.xyz.xy + nodeVar2.xyz.yz ) - vec2<f32>( 1.0 ) ) * vec2<f32>( 0.012, 0.05 ) ) ) );
	DiffuseColor = vec4<f32>( ( vec3<f32>( 0.001, 0.004, 0.008 ) + ( nodeVar3.xyz * vec3<f32>( ( ( pow( ( 1.0 - normalize( ( render.cameraPosition - v_positionWorld ) ).y ), 4.0 ) * 0.85 ) + 0.05 ) ) ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform6 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
