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

struct nodeUniform3Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 3 ) @group( 0 )
var<uniform> nodeUniform3 : nodeUniform3Struct;

struct objectStruct {
	nodeUniform1 : vec2<f32>,
	nodeUniform2 : f32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, nodeVarying0 );
	nodeVar1 = nodeVar0;

	for ( var i : i32 = 0; i < 16; i ++ ) {

		nodeVar2 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + ( ( ( object.nodeUniform1 * vec2<f32>( object.nodeUniform2 ) ) * vec2<f32>( nodeVar1.w ) ) * nodeUniform3.value[ i ].xy ) ) );
		nodeVar3 = max( nodeVar2.xyz, nodeVar1.xyz );
		nodeVar1.x = nodeVar3[ 0 ];
		nodeVar1.y = nodeVar3[ 1 ];
		nodeVar1.z = nodeVar3[ 2 ];

	}


	// result

	output.color = vec4<f32>( nodeVar1.xyz, nodeVar1.w );

	return output;

}
