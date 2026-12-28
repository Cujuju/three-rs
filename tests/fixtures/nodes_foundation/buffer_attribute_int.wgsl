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
fn main( @location( 0 ) @interpolate(flat, either) nodeVarying4 : i32 ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( f32( nodeVarying4 ), 0.0, 0.0, 1.0 );

	return output;

}
