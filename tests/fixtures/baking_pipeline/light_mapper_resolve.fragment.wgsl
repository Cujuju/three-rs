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
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : bool;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : f32;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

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


	// result

	output.color = vec4<f32>( ( nodeVar1.xyz / vec3<f32>( max( nodeVar1.w, 0.0001 ) ) ), nodeVar5 );

	return output;

}
