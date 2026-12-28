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
fn sRGBTransferEOTF ( color : vec3<f32> ) -> vec3<f32> {

	


	return mix( pow( ( ( color * vec3<f32>( 0.9478672986 ) ) + vec3<f32>( 0.0521327014 ) ), vec3<f32>( 2.4 ) ), ( color * vec3<f32>( 0.0773993808 ) ), vec3<f32>( ( color <= vec3<f32>( 0.04045 ) ) ) );

}


fn sRGBTransferOETF ( color : vec3<f32> ) -> vec3<f32> {

	


	return mix( ( ( pow( color, vec3<f32>( 0.41666 ) ) * vec3<f32>( 1.055 ) ) - vec3<f32>( 0.055 ) ), ( color * vec3<f32>( 12.92 ) ), vec3<f32>( ( color <= vec3<f32>( 0.0031308 ) ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec4<f32>( nodeVarying4, 0.0, 1.0 );
	let nodeConst1 = vec4<f32>( sRGBTransferEOTF( nodeConst0.xyz ), nodeConst0.w );
	let nodeConst2 = vec4<f32>( ( mat3x3<f32>( 1.33049177138492, 0.07604741064162997, 0.014348857142200001, -0.29009372647122994, 0.92948453723073, -0.12830937466429998, -0.022059620958499976, -0.0016199523209800143, 1.10529417023294 ) * nodeConst1.xyz ), nodeConst1.w );

	// result

	output.color = vec4<f32>( sRGBTransferOETF( nodeConst2.xyz ), nodeConst2.w );

	return output;

}
