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

// codes


@fragment
fn main(  ) -> OutputStruct {

	// flow
	// code

	c = 0.0;
	c = ( c + 1.0 );
	let nodeConst0 = ( c * 2.0 );
	c = ( c + 1.0 );
	let nodeConst1 = ( c * 2.0 );
	c = ( c + 1.0 );
	let nodeConst2 = ( c * 2.0 );

	// result

	output.color = vec4<f32>( ( nodeConst0 + nodeConst0 ), ( nodeConst1 + nodeConst1 ), ( nodeConst2 + nodeConst2 ), ( nodeConst0 + nodeConst0 ) );

	return output;

}
