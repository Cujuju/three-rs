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

	c = 1.0;
	var nodeVar0 : array< f32, 1 > = array< f32, 1 >( c );

	for ( var k : i32 = 0; k < 2; k ++ ) {

		c = ( c + ( ( array< f32, 1 >( c )[ 0u ] + nodeVar0[ 0u ] ) + array< f32, 1 >( 2.0 )[ 0u ] ) );

	}


	// result

	output.color = vec4<f32>( c, 0.0, 0.0, 1.0 );

	return output;

}
