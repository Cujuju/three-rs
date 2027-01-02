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
fn fn1 ( color : vec3<f32> ) -> vec3<f32> {

	


	return mix( pow( ( ( color * vec3<f32>( 0.9478672986 ) ) + vec3<f32>( 0.0521327014 ) ), vec3<f32>( 2.4 ) ), ( color * vec3<f32>( 0.0773993808 ) ), vec3<f32>( ( color <= vec3<f32>( 0.04045 ) ) ) );

}


fn fn2 ( color : vec3<f32> ) -> vec3<f32> {

	


	return mix( ( ( pow( color, vec3<f32>( 0.41666 ) ) * vec3<f32>( 1.055 ) ) - vec3<f32>( 0.055 ) ), ( color * vec3<f32>( 12.92 ) ), vec3<f32>( ( color <= vec3<f32>( 0.0031308 ) ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec4<f32>( nodeVarying3, 0.0, 1.0 );
	let nodeConst1 = vec4<f32>( fn1( nodeConst0.xyz ), nodeConst0.w );
	let nodeConst2 = vec4<f32>( ( mat3x3<f32>( 1.2249399378491899, -0.04205682284573997, -0.019637564160109998, -0.2249401580556901, 1.04205691839537, -0.07863604522863002, 2.4796700248685966e-9, 1.207790996382574e-8, 1.09827362260403 ) * nodeConst1.xyz ), nodeConst1.w );

	// result

	output.color = vec4<f32>( fn2( nodeConst2.xyz ), nodeConst2.w );

	return output;

}
