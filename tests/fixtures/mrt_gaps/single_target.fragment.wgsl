// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	
};
var<private> output : OutputType;

// uniforms


// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputType {

	// flow
	// code

	output.m0 = vec4<f32>( vec3<f32>( nodeVarying3, 0.0 ), 1.0 );

	// result

	return output;

}
