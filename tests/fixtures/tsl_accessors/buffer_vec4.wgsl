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

struct NodeBuffer_1383Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 0 ) @group( 1 )
var<uniform> NodeBuffer_1383 : NodeBuffer_1383Struct;

// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = NodeBuffer_1383.value[ i32( ( nodeVarying4.x * 4.0 ) ) ];

	return output;

}
