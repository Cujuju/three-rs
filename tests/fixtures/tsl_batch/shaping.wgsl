// Three.js r188 - Node System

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
fn fn8 ( x : f32, a : f32, b : f32 ) -> f32 {

	


	return pow( ( pow( x, a ) / ( pow( x, a ) + pow( ( 1.0 - x ), b ) ) ), ( 1.0 / a ) );

}


fn fn7 ( x : f32, k : f32 ) -> f32 {

	var nodeVar0 : f32;


	if ( ( x < 0.5 ) ) {

		nodeVar0 = ( pow( ( 2.0 * x ), k ) * 0.5 );

	} else {

		nodeVar0 = ( 1.0 - ( pow( ( 2.0 * ( 1.0 - x ) ), k ) * 0.5 ) );

	}


	return nodeVar0;

}


fn fn6 ( x : f32, k : f32 ) -> f32 {

	


	return pow( ( 4.0 * ( x * ( 1.0 - x ) ) ), k );

}


fn fn9 ( x : f32, k : f32 ) -> f32 {

	

	let nodeConst0 = max( abs( ( 3.141592653589793 * ( ( k * x ) - 1.0 ) ) ), 0.000001 );

	return ( sin( nodeConst0 ) / nodeConst0 );

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( fn8( nodeVarying3.x, 2.0, 3.0 ), fn7( nodeVarying3.x, 2.0 ), fn6( nodeVarying3.y, 2.0 ), fn9( nodeVarying3.x, 3.0 ) );

	return output;

}
