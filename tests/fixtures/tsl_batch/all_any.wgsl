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

	output.color = vec4<f32>( f32( all( vec2<bool>( ( nodeVarying3.x > 0.5 ), ( nodeVarying3.y > 0.5 ) ) ) ), f32( any( vec3<bool>( ( nodeVarying3.x < 0.25 ), ( nodeVarying3.y < 0.25 ), false ) ) ), f32( all( ( nodeVarying3 > vec2<f32>( 0.5, 0.5 ) ) ) ), f32( any( ( nodeVarying3 < vec2<f32>( 0.5, 0.5 ) ) ) ) );

	return output;

}
