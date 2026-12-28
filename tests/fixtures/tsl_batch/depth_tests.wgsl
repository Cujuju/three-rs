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
fn fn29 ( depth : f32, referenceDepth : f32 ) -> bool {

	


	return ( depth < referenceDepth );

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( f32( ( nodeVarying3.x >= 1.0 ) ), f32( fn29( nodeVarying3.x, nodeVarying3.y ) ), 0.0, 1.0 );

	return output;

}
