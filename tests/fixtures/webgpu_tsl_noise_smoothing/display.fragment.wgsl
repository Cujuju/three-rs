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
@binding( 0 ) @group( 1 ) var nodeUniform1_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform1 : texture_2d<f32>;

struct renderStruct {
	nodeUniform0 : vec2<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code


	if ( ( abs( ( fragCoord.xy.x - ( render.nodeUniform0.x * 0.5 ) ) ) < 1.0 ) ) {

		nodeVar0 = vec4<f32>( 1.0, 0.3, 0.1, 1.0 );

	} else {

		nodeVar1 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeVarying0 );
		let nodeConst0 = nodeVar1;
		nodeVar0 = vec4<f32>( vec3<f32>( nodeConst0.x ), 1.0 );

	}


	// result

	output.color = nodeVar0;

	return output;

}
