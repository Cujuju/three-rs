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
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	c = 0.0;

	if ( ( nodeVarying4.x < 0.25 ) ) {

		c = 0.25;
		

	} else {


		if ( ( nodeVarying4.x < 0.5 ) ) {

			c = 0.5;
			

		} else {

			c = 1.0;
			

		}

		

	}


	// result

	output.color = vec4<f32>( c, 0.0, 0.0, 1.0 );

	return output;

}
