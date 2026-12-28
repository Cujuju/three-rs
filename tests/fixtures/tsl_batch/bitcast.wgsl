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


	// result

	output.color = vec4<f32>( f32( bitcast<i32>( nodeVarying3.x ) ), f32( bitcast<u32>( nodeVarying3.y ) ), bitcast<f32>( i32( ( nodeVarying3.x * 10.0 ) ) ), bitcast<f32>( u32( ( nodeVarying3.y * 10.0 ) ) ) );

	return output;

}
