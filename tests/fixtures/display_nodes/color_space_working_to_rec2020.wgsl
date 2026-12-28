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


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec4<f32>( nodeVarying4, 0.0, 1.0 );

	// result

	output.color = vec4<f32>( ( mat3x3<f32>( 0.47271895045796, -0.11049135618870995, -0.029513779749379992, 0.42363366051204, 1.0773395671508599, 0.1451459197238, 0.07118415805498998, 0.02541417060638, 0.8924810822015801 ) * nodeConst0.xyz ), nodeConst0.w );

	return output;

}
