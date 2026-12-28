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
var<private> v : f32;

// codes


@fragment
fn main(  ) -> OutputStruct {

	// flow
	// code

	v = 0.0;
	let nodeConst0 = ( v + 0.125 );
	v = nodeConst0;
	v = nodeConst0;

	// result

	output.color = vec4<f32>( ( nodeConst0 + nodeConst0 ), 0.0, 0.0, 1.0 );

	return output;

}
