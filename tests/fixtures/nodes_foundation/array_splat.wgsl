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

	output.color = vec4<f32>( array< f32, 3 >( nodeVarying4.x, nodeVarying4.x, nodeVarying4.x )[ i32( ( nodeVarying4.x * 2.0 ) ) ], 0.0, 0.0, 1.0 );

	return output;

}
