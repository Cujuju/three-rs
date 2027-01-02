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

struct nodeUniform0Struct {
	value : array< mat4x4<f32>, 2 >
};
@binding( 0 ) @group( 1 )
var<uniform> nodeUniform0 : nodeUniform0Struct;

// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( ( mat3x3<f32>( nodeUniform0.value[ i32( ( nodeVarying3.x * 2.0 ) ) ][ 0 ].xyz, nodeUniform0.value[ i32( ( nodeVarying3.x * 2.0 ) ) ][ 1 ].xyz, nodeUniform0.value[ i32( ( nodeVarying3.x * 2.0 ) ) ][ 2 ].xyz ) * vec3<f32>( nodeVarying3, 1.0 ) ), 1.0 );

	return output;

}
