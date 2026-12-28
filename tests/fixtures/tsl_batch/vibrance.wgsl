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
fn fn43 ( color : vec3<f32>, adjustment : f32 ) -> vec3<f32> {

	

	let nodeConst0 = max( color.x, max( color.y, color.z ) );

	return max( mix( color, vec3<f32>( nodeConst0 ), ( ( ( nodeConst0 - ( ( ( color.x + color.y ) + color.z ) / 3.0 ) ) * adjustment ) * -3.0 ) ), vec3<f32>( 0.0 ) );

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( ( fn43( vec3<f32>( nodeVarying3, 0.5 ), nodeVarying3.x ) + fn43( vec3<f32>( nodeVarying3.y, nodeVarying3.x, 0.25 ), 0.0 ) ), 1.0 );

	return output;

}
