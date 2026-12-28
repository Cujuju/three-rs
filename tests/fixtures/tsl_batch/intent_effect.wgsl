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
var<private> c : f32;
var<private> first : f32;
var<private> read : f32;

// codes


@fragment
fn main(  ) -> OutputStruct {

	// flow
	// code

	c = 1.0;
	c = ( c + 1.0 );
	let nodeConst0 = ( c * 2.0 );
	first = nodeConst0;
	c = 3.0;
	var nodeVar0 : f32 = nodeConst0;
	read = nodeVar0;
	nodeVar0 = 4.0;

	// result

	output.color = vec4<f32>( first, read, nodeVar0, 1.0 );

	return output;

}
