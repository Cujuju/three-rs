// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : f32,
	
};
var<private> output : OutputType;

// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : vec2<f32>
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;

// codes
fn fn144 ( screenTexel : vec2<i32>, beautySize : vec2<f32>, resolveSize : vec2<f32> ) -> vec2<i32> {

	


	return vec2<i32>( floor( ( ( vec2<f32>( screenTexel ) * beautySize ) / resolveSize ) ) );

}


fn fn34 ( color : vec4<f32> ) -> vec4<f32> {

	var nodeVar0 : vec4<f32>;


	nodeVar0 = select( vec4<f32>( 0.0 ), min( color, vec4<f32>( 65504.0 ) ), ( color > vec4<f32>( 0.0 ) ) );


	return nodeVar0;

}




@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	nodeVar0 = textureLoad( nodeUniform0, fn144( vec2<i32>( floor( ( fragCoord.xy - vec2<f32>( 0.5 ) ) ) ), vec2<f32>( textureDimensions( nodeUniform0, 0 ) ), object.nodeUniform1 ), u32( 0u ) );
	output.m0 = fn34( nodeVar0 );
	output.m1 = 1.0;

	// result

	return output;

}
