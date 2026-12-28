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

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform0 : vec2<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars


// codes


@fragment
fn main(  ) -> OutputStruct {

	// flow
	// code

	let cameraViewport = vec4<f32>( 0.0, 0.0, render.nodeUniform0.x, render.nodeUniform0.y );

	// result

	output.color = vec4<f32>( cameraViewport.xy, cameraViewport.zw );

	return output;

}
