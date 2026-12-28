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
var<private> nodeVar0 : f32;

// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( nodeVarying4 * vec2<f32>( 2.0 ) );

	if ( ( ( ( ( nodeConst0.x < 0.0 ) || ( nodeConst0.x > 1.0 ) ) || ( nodeConst0.y < 0.0 ) ) || ( nodeConst0.y > 1.0 ) ) ) {

		nodeVar0 = 0.0;

	} else {

		nodeVar0 = 1.0;

	}


	// result

	output.color = vec4<f32>( nodeVar0 );

	return output;

}
