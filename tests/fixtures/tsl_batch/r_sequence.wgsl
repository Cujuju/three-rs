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


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = i32( ( nodeVarying3.x * 1000.0 ) );

	// result

	output.color = ( ( ( vec4<f32>( ( ( vec4<u32>( 3679390609u, 3152041523u, 2700274806u, 2313257605u ) * vec4<u32>( u32( nodeConst0 ) ) ) >> vec4<u32>( 8u, 8u, 8u, 8u ) ) ) * vec4<f32>( 5.960464477539063e-8 ) ) + vec4<f32>( ( vec3<f32>( ( ( vec3<u32>( 3518319155u, 2882110345u, 2360945575u ) * vec3<u32>( u32( nodeConst0 ) ) ) >> vec3<u32>( 8u, 8u, 8u ) ) ) * vec3<f32>( 5.960464477539063e-8 ) ), ( f32( ( ( 2654435769u * u32( nodeConst0 ) ) >> 8u ) ) * 5.960464477539063e-8 ) ) ) + vec4<f32>( vec3<f32>( ( vec2<f32>( ( ( vec2<u32>( 3242174889u, 2447445414u ) * vec2<u32>( u32( nodeConst0 ) ) ) >> vec2<u32>( 8u, 8u ) ) ) * vec2<f32>( 5.960464477539063e-8 ) ), 0.0 ), 1.0 ).xyxy );

	return output;

}
