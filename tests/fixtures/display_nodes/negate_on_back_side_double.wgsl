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
var<private> normalLocal : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec3<f32>,
	@builtin( front_facing ) isFront : bool ) -> OutputStruct {

	// flow
	// code

	normalLocal = nodeVarying4;

	// result

	output.color = vec4<f32>( ( normalLocal * vec3<f32>( ( ( f32( isFront ) * 2.0 ) - 1.0 ) ) ), 1.0 );

	return output;

}
