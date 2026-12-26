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

struct renderStruct {
	nodeUniform0 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars


// codes
fn fn24 ( uv : vec2<f32>, rotation : f32, center : vec2<f32> ) -> vec2<f32> {

	

	let nodeConst0 = cos( rotation );
	let nodeConst1 = sin( rotation );

	return ( ( mat2x2<f32>( nodeConst0, nodeConst1, ( - nodeConst1 ), nodeConst0 ) * ( uv - center ) ) + center );

}


fn fn25 ( uv : vec2<f32>, strength : f32, center : vec2<f32> ) -> vec2<f32> {

	

	let nodeConst0 = ( uv - center );
	let nodeConst1 = dot( nodeConst0, nodeConst0 );

	return ( uv + ( nodeConst0 * vec2<f32>( ( ( nodeConst1 * nodeConst1 ) * strength ) ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( fn24( nodeVarying3, render.nodeUniform0, vec2<f32>( 0.5, 0.5 ) ), fn25( nodeVarying3, 10.0, vec2<f32>( 0.5, 0.5 ) ) );

	return output;

}
