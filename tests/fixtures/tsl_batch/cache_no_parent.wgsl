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

	nodeVar0 = ( ( nodeVarying4.x * 2.0 ) + 1.0 );
	let nodeConst0 = ( nodeVarying4.y * 5.0 );

	// result

	output.color = vec4<f32>( ( ( nodeVar0 + nodeConst0 ) + nodeConst0 ), ( nodeVar0 * ( nodeVarying4.y * 5.0 ) ), ( nodeVar0 - nodeConst0 ), 1.0 );

	return output;

}
