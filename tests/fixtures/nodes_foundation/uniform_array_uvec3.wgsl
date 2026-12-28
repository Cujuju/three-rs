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

struct NodeBuffer_969Struct {
	value : array< vec4<u32>, 1 >
};
@binding( 0 ) @group( 1 )
var<uniform> NodeBuffer_969 : NodeBuffer_969Struct;

// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( vec3<f32>( NodeBuffer_969.value[ i32( ( nodeVarying4.x * 2.0 ) ) ].xyz ), 1.0 );

	return output;

}
