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

struct NodeBuffer_957Struct {
	value : array< vec4<i32>, 2 >
};
@binding( 0 ) @group( 1 )
var<uniform> NodeBuffer_957 : NodeBuffer_957Struct;

// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( vec2<f32>( NodeBuffer_957.value[ i32( ( nodeVarying4.x * 2.0 ) ) ].xy ), 0.0, 1.0 );

	return output;

}
