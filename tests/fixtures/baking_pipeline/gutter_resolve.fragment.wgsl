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
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;
@binding( 2 ) @group( 0 ) var nodeUniform1_sampler : sampler;
@binding( 3 ) @group( 0 ) var nodeUniform1 : texture_2d<f32>;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec2<i32>( fragCoord.xy );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst0, u32( 0u ) );
	nodeVar1 = nodeVar0;

	if ( ( nodeVar1.w <= 0.0 ) ) {

		nodeVar2 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5 ) ) / vec2<f32>( textureDimensions( nodeUniform0, 0 ) ) ), 0.0 );
		nodeVar1 = vec4<f32>( nodeVar2.xyz, 0.0 );
		

	}


	// result

	output.color = nodeVar1;

	return output;

}
