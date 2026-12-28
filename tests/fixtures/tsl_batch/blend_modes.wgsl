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
fn fn36 ( base : vec3<f32>, blend : vec3<f32> ) -> vec3<f32> {

	


	return ( vec3<f32>( 1.0 ) - min( vec3<f32>( 1.0 ), ( ( vec3<f32>( 1.0 ) - base ) / blend ) ) );

}


fn fn37 ( base : vec3<f32>, blend : vec3<f32> ) -> vec3<f32> {

	


	return min( ( base / ( vec3<f32>( 1.0 ) - blend ) ), vec3<f32>( 1.0 ) );

}


fn fn38 ( base : vec3<f32>, blend : vec3<f32> ) -> vec3<f32> {

	


	return ( vec3<f32>( 1.0 ) - ( ( vec3<f32>( 1.0 ) - base ) * ( vec3<f32>( 1.0 ) - blend ) ) );

}


fn fn40 ( base : vec4<f32>, blend : vec4<f32> ) -> vec4<f32> {

	

	let nodeConst0 = ( blend.w + ( base.w * ( 1.0 - blend.w ) ) );

	return vec4<f32>( ( ( ( blend.xyz * vec3<f32>( blend.w ) ) + ( ( base.xyz * vec3<f32>( base.w ) ) * vec3<f32>( ( 1.0 - blend.w ) ) ) ) / vec3<f32>( nodeConst0 ) ), nodeConst0 );

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec3<f32>( nodeVarying3, 0.5 );
	let nodeConst1 = vec3<f32>( nodeVarying3.y, 0.25, nodeVarying3.x );

	// result

	output.color = ( vec4<f32>( ( ( fn36( nodeConst0, nodeConst1 ) + fn37( nodeConst0, nodeConst1 ) ) + fn38( nodeConst0, nodeConst1 ) ), 1.0 ) + fn40( vec4<f32>( nodeConst0, nodeVarying3.x ), vec4<f32>( nodeConst1, nodeVarying3.y ) ) );

	return output;

}
