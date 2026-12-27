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
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;

// codes
fn fn29 ( depth : f32, referenceDepth : f32 ) -> bool {

	


	return ( depth > referenceDepth );

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	if ( ( nodeVarying3.x <= 0.0 ) ) {

		nodeVar0 = 1.0;

	} else {

		nodeVar0 = 0.0;

	}


	if ( fn29( nodeVarying3.x, nodeVarying3.y ) ) {

		nodeVar1 = 1.0;

	} else {

		nodeVar1 = 0.0;

	}


	// result

	output.color = vec4<f32>( ( ( 0.5 * 80.0 ) / ( ( ( 0.5 - 80.0 ) * nodeVarying3.x ) - 0.5 ) ), ( ( ( 80.0 - 0.5 ) * nodeVarying3.x ) - 80.0 ), nodeVar0, nodeVar1 );

	return output;

}
