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

struct NodeBuffer_994Struct {
	value : array< mat4x4<f32>, 2 >
};
@binding( 0 ) @group( 1 )
var<uniform> NodeBuffer_994 : NodeBuffer_994Struct;

// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( ( mat3x3<f32>( NodeBuffer_994.value[ i32( ( nodeVarying4.x * 2.0 ) ) ][ 0 ].xyz, NodeBuffer_994.value[ i32( ( nodeVarying4.x * 2.0 ) ) ][ 1 ].xyz, NodeBuffer_994.value[ i32( ( nodeVarying4.x * 2.0 ) ) ][ 2 ].xyz ) * vec3<f32>( nodeVarying4, 1.0 ) ), 1.0 );

	return output;

}
