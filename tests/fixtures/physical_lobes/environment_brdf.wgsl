// Three.js r187dev - Node System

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

// vars
var<private> nodeVar0 : vec2<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, vec2<f32>( nodeVarying4.x, nodeVarying4.y ) ).xy;

	// result

	output.color = vec4<f32>( ( ( vec3<f32>( 0.04, 0.5, 1.0 ) * vec3<f32>( nodeVar0.x ) ) + vec3<f32>( ( 1.0 * nodeVar0.y ) ) ), 1.0 );

	return output;

}
