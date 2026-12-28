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

	output.color = vec4<f32>( faceForward( vec3<f32>( nodeVarying3, 1.0 ), vec3<f32>( 0.0, 0.0, 1.0 ), vec3<f32>( nodeVarying3.y, nodeVarying3.x, 0.5 ) ), inverseSqrt( ( nodeVarying3.x + 1.0 ) ) );

	return output;

}
