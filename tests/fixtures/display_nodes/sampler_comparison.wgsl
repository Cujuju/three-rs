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
@binding( 0 ) @group( 1 ) var nodeUniform0_sampler : sampler_comparison;
@binding( 1 ) @group( 1 ) var nodeUniform0 : texture_depth_2d;

// vars


// codes
fn compareWith ( tex : texture_depth_2d, tex_sampler : sampler_comparison, coord : vec2<f32>, z : f32 ) -> vec4<f32> {
					return vec4<f32>( textureSampleCompare( tex, tex_sampler, coord, z ) );
				}
			



@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = compareWith( nodeUniform0, nodeUniform0_sampler, nodeVarying4, nodeVarying4.x );

	return output;

}
