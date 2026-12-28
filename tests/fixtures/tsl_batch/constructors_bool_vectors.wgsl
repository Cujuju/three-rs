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

	output.color = ( ( vec4<f32>( vec2<f32>( vec2<bool>( ( nodeVarying3.x > 0.5 ), true ) ), vec2<f32>( vec3<bool>( true, false, ( nodeVarying3.y < 0.5 ) ).xy ) ) + vec4<f32>( f32( ( nodeVarying3.x > nodeVarying3.y ) ) ) ) + vec4<f32>( vec4<bool>( true, false, true, false ) ) );

	return output;

}
