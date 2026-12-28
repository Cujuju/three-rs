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

	output.color = vec4<f32>( f32( pack2x16snorm(nodeVarying3) ), f32( pack2x16unorm(nodeVarying3) ), f32( pack2x16float(nodeVarying3) ), ( f32( pack4x8snorm(vec4<f32>( nodeVarying3, 0.0, 1.0 )) ) + f32( pack4x8unorm(vec4<f32>( nodeVarying3, 0.0, 1.0 )) ) ) );

	return output;

}
