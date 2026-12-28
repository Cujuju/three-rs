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

	let nodeConst0 = array< f32, 2 >( nodeVarying4.x, nodeVarying4.y );

	// result

	output.color = vec4<f32>( nodeConst0[ 0u ], nodeConst0[ 1u ], nodeConst0[ i32( ( nodeVarying4.x * 2.0 ) ) ], 1.0 );

	return output;

}
