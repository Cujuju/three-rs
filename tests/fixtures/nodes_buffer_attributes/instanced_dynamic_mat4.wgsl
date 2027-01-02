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


// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec4<f32>,
	@location( 1 ) nodeVarying4 : vec4<f32>,
	@location( 2 ) nodeVarying5 : vec4<f32>,
	@location( 3 ) nodeVarying6 : vec4<f32>,
	@location( 4 ) nodeVarying7 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = ( mat4x4<f32>( nodeVarying3, nodeVarying4, nodeVarying5, nodeVarying6 ) * vec4<f32>( nodeVarying7, 0.0, 1.0 ) );

	return output;

}
