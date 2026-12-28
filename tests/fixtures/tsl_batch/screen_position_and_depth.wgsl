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
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars


// codes
fn fn31 ( clipPosition : vec4<f32> ) -> vec2<f32> {

	var nodeVar0 : vec2<f32>;

	nodeVar0 = ( ( ( clipPosition.xy / vec2<f32>( clipPosition.w ) ) * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) );

	return vec2<f32>( nodeVar0.x, ( 1.0 - nodeVar0.y ) );

}


fn fn32 ( viewPosition : vec3<f32>, projectionMatrix : mat4x4<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( projectionMatrix * vec4<f32>( viewPosition, 1.0 ) );

	return vec3<f32>( fn31( nodeConst0 ), ( nodeConst0.z / nodeConst0.w ) );

}




@fragment
fn main( @location( 0 ) v_positionView : vec3<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( fn32( v_positionView, render.cameraProjectionMatrix ), 1.0 );

	return output;

}
