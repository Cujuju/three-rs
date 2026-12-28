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
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;
@binding( 1 ) @group( 0 ) var nodeUniform1 : texture_2d<f32>;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : bool;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec2<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	let nodeConst0 = vec2<i32>( fragCoord.xy );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst0, u32( 0u ) );
	nodeVar1 = nodeVar0;
	nodeVar2 = ( nodeVar1.w > 0.0 );
	nodeVar3 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

	if ( ( nodeVar1.w == 0.0 ) ) {


		for ( var x : i32 = -2; x <= 2; x ++ ) {

			for ( var y : i32 = -2; y <= 2; y ++ ) {

				nodeVar4 = textureLoad( nodeUniform0, clamp( ( nodeConst0 + vec2<i32>( x, y ) ), vec2<i32>( 0, 0 ), vec2<i32>( 199, 199 ) ), u32( 0u ) );

				if ( ( nodeVar4.w > 0.0 ) ) {

					nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar4.xyz / vec3<f32>( nodeVar4.w ) ), 1.0 ) );
					

				}


			}

		}

		nodeVar1 = nodeVar3;
		

	}


	if ( nodeVar2 ) {

		nodeVar5 = 1.0;

	} else {

		nodeVar5 = 0.0;

	}

	let nodeConst1 = vec4<f32>( ( nodeVar1.xyz / vec3<f32>( max( nodeVar1.w, 0.0001 ) ) ), nodeVar5 );
	output.m0 = nodeConst1;
	let nodeConst2 = vec2<i32>( fragCoord.xy );
	nodeVar7 = textureLoad( nodeUniform0, nodeConst2, u32( 0u ) );

	if ( ( nodeVar7.w > 0.0 ) ) {

		nodeVar8 = textureLoad( nodeUniform1, nodeConst2, u32( 0u ) ).xy;
		let nodeConst3 = ( nodeVar8 / vec2<f32>( max( nodeVar7.w, 1.0 ) ) );
		nodeVar6 = ( max( ( nodeConst3.y - ( nodeConst3.x * nodeConst3.x ) ), 0.0 ) / max( ( nodeVar7.w - 1.0 ), 1.0 ) );

	} else {

		nodeVar6 = -1.0;

	}

	output.m1 = nodeVar6;

	// result

	return output;

}
