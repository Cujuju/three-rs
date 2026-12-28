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


// codes
fn pick_float ( a : f32 ) -> f32 {

	


	return ( a * 2.0 );

}


fn pick_vec2 ( a : vec2<f32> ) -> f32 {

	


	return ( a.x + a.y );

}


fn pick_both ( a : f32, b : f32 ) -> f32 {

	


	return ( a + b );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( pick_float( nodeVarying4.x ), pick_vec2( nodeVarying4 ), pick_both( nodeVarying4.x, nodeVarying4.y ), pick_float( 1.0 ) );

	return output;

}
