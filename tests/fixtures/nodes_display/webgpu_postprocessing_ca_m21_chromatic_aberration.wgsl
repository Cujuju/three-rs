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
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : vec2<f32>,
	nodeUniform2 : f32,
	nodeUniform3 : f32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( nodeVarying0 - object.nodeUniform1 );
	let nodeConst1 = ( object.nodeUniform3 * length( nodeConst0 ) );
	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, ( ( object.nodeUniform1 + ( nodeConst0 * vec2<f32>( ( 1.0 + ( ( object.nodeUniform2 * 0.02 ) * object.nodeUniform3 ) ) ) ) ) + ( ( nodeConst0 * vec2<f32>( nodeConst1 ) ) * vec2<f32>( 0.01 ) ) ) );
	nodeVar1 = textureSample( nodeUniform0, nodeUniform0_sampler, ( ( object.nodeUniform1 + ( nodeConst0 * vec2<f32>( 1.0 ) ) ) + ( ( nodeConst0 * vec2<f32>( nodeConst1 ) ) * vec2<f32>( 0.0 ) ) ) );
	nodeVar2 = textureSample( nodeUniform0, nodeUniform0_sampler, ( ( object.nodeUniform1 + ( nodeConst0 * vec2<f32>( ( 1.0 - ( ( object.nodeUniform2 * 0.02 ) * object.nodeUniform3 ) ) ) ) ) + ( ( nodeConst0 * vec2<f32>( nodeConst1 ) ) * vec2<f32>( -0.01 ) ) ) );
	nodeVar3 = textureSample( nodeUniform0, nodeUniform0_sampler, nodeVarying0 );

	// result

	output.color = vec4<f32>( nodeVar0.x, nodeVar1.y, nodeVar2.z, nodeVar3.w );

	return output;

}
