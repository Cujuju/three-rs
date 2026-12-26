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
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let first = 1.0;
	let second = 2.0;

	// result

	output.color = vec4<f32>( ( nodeVarying3.x * 2.0 ), nodeVarying3.y, 0.0, 1.0 );

	return output;

}
