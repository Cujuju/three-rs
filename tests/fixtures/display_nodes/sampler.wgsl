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


// codes
fn sampleWith ( tex : texture_2d<f32>, tex_sampler : sampler, coord : vec2<f32> ) -> vec4<f32> {
					return textureSample( tex, tex_sampler, coord );
				}
			



@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = sampleWith( nodeUniform0, nodeUniform0_sampler, nodeVarying4 );

	return output;

}
