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
@binding( 3 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;

struct nodeUniform4Struct {
	value : array< vec4<f32>, 64 >
};
@binding( 5 ) @group( 0 )
var<uniform> nodeUniform4 : nodeUniform4Struct;

struct objectStruct {
	nodeUniform1 : vec2<f32>,
	nodeUniform2 : f32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	var nodeVar0 : vec3<f32> = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < 64; i ++ ) {

		nodeVar1 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeVarying0 ).x;
		nodeVar2 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + ( ( ( object.nodeUniform1 * vec2<f32>( object.nodeUniform2 ) ) * vec2<f32>( nodeVar1 ) ) * nodeUniform4.value[ i ].xy ) ) );
		nodeVar0 = ( nodeVar0 + nodeVar2.xyz );

	}

	nodeVar0 = ( nodeVar0 / vec3<f32>( 64.0 ) );
	nodeVar1 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeVarying0 ).x;

	// result

	output.color = vec4<f32>( nodeVar0, nodeVar1 );

	return output;

}
