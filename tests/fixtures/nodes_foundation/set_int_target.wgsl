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

	output.color = vec4<f32>( vec4<f32>( nodeVarying4, 0.0, 1.0 ).x, vec4<f32>( nodeVarying4, 0.0, 1.0 ).y, vec4<f32>( nodeVarying4, 0.0, 1.0 ).z, 1 );

	return output;

}
