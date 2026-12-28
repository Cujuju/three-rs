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


// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec4<f32>( nodeVarying4, 0.0, 1.0 );

	// result

	output.color = vec4<f32>( ( ( nodeConst0.xyz * vec3<f32>( 2.0 ) ) + vec3<f32>( 0.125 ) ), nodeConst0.w );

	return output;

}
