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


// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = ( ( ( mat4x4<f32>( vec4<f32>( nodeVarying4.x, 0.0, 0.0, 0.0 ), vec4<f32>( 0.0, nodeVarying4.y, 0.0, 0.0 ), vec4<f32>( 0.0, 0.0, 1.0, 0.0 ), vec4<f32>( 0.0, 0.0, 0.0, 1.0 ) ) * mat4x4<f32>( 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 2.0, 3.0, 1.0 ) ) * mat4x4<f32>( 1.0, 5.0, 9.0, 13.0, 2.0, 6.0, 10.0, 14.0, 3.0, 7.0, 11.0, 15.0, 4.0, 8.0, 12.0, 16.0 ) ) * vec4<f32>( nodeVarying4, 0.0, 1.0 ) );

	return output;

}
