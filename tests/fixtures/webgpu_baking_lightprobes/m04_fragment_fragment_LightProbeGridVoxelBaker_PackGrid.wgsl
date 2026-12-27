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
@binding( 1 ) @group( 0 ) var nodeUniform1 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : i32,
	nodeUniform2 : i32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = i32( fragCoord.xy.x );
	let nodeConst1 = i32( fragCoord.xy.y );

	if ( ( object.nodeUniform0 == 6 ) ) {

		nodeVar1 = textureLoad( nodeUniform1, vec2<i32>( ( ( object.nodeUniform0 * 16 ) + nodeConst0 ), ( ( nodeConst1 * 16 ) + object.nodeUniform2 ) ), u32( 0u ) );
		nodeVar0 = vec4<f32>( nodeVar1.xyz, 0.0 );

	} else {

		nodeVar1 = textureLoad( nodeUniform1, vec2<i32>( ( ( object.nodeUniform0 * 16 ) + nodeConst0 ), ( ( nodeConst1 * 16 ) + object.nodeUniform2 ) ), u32( 0u ) );
		nodeVar0 = nodeVar1;

	}


	// result

	output.color = nodeVar0;

	return output;

}
