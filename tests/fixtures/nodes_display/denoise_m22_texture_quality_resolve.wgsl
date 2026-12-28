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

struct objectStruct {
	nodeUniform1 : vec2<f32>
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec2<i32>( fragCoord.xy );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst0, u32( 0u ) );
	nodeVar1 = nodeVar0;

	if ( ( nodeVar1.w >= 0.0 ) ) {

		nodeVar2 = 1.0;

	} else {

		nodeVar2 = 0.0;

	}

	nodeVar3 = vec4<f32>( nodeVar1.xyz, nodeVar2 );

	if ( ( nodeVar1.w < 0.0 ) ) {

		nodeVar4 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

		for ( var y : i32 = -2; y <= 2; y ++ ) {

			for ( var x : i32 = -2; x <= 2; x ++ ) {

				nodeVar5 = textureLoad( nodeUniform0, clamp( ( nodeConst0 + vec2<i32>( x, y ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
				nodeVar6 = nodeVar5;

				if ( ( nodeVar6.w >= 0.0 ) ) {

					nodeVar4 = ( nodeVar4 + vec4<f32>( nodeVar6.xyz, 1.0 ) );
					

				}


			}

		}


		if ( ( nodeVar4.w > 0.0 ) ) {

			nodeVar3 = vec4<f32>( ( nodeVar4.xyz / vec3<f32>( nodeVar4.w ) ), 0.0 );
			

		}

		

	}


	// result

	output.color = nodeVar3;

	return output;

}
