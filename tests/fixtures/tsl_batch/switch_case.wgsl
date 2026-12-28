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
var<private> c : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	c = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst0 = i32( ( nodeVarying4.x * 4.0 ) );

	if ( ( f32( nodeConst0 ) == 0.0 ) ) {

		c = vec3<f32>( 1.0, 0.0, 0.0 );
		

	} else {


		if ( ( ( f32( nodeConst0 ) == 1.0 ) || ( f32( nodeConst0 ) == 2.0 ) ) ) {

			c = vec3<f32>( 0.0, 1.0, 0.0 );
			

		} else {

			c = vec3<f32>( 0.0, 0.0, 1.0 );
			

		}

		

	}


	// result

	output.color = vec4<f32>( c, 1.0 );

	return output;

}
