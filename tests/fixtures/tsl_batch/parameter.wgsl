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

	for ( var k : i32 = 0; k < 4; k ++ ) {

		c = ( c + f32( k ) );

	}


	// result

	output.color = vec4<f32>( c, 0.0, 0.0, 1.0 );

	return output;

}
