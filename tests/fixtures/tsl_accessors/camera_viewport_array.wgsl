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

struct cameraViewportsStruct {
	value : array< vec4<f32>, 2 >
};
@binding( 0 ) @group( 0 )
var<uniform> cameraViewports : cameraViewportsStruct;

// vars


// codes


@fragment
fn main( @location( 0 ) @interpolate(flat, either) v_cameraIndex : u32 ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( cameraViewports.value[ v_cameraIndex ].xy, cameraViewports.value[ v_cameraIndex ].zw );

	return output;

}
