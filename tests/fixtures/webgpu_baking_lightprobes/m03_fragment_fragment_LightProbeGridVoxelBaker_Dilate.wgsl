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
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = i32( fragCoord.xy.x );
	let nodeConst1 = i32( fragCoord.xy.y );
	let nodeConst2 = ( nodeConst0 / 16 );
	let nodeConst3 = ( nodeConst0 - ( nodeConst2 * 16 ) );
	let nodeConst4 = ( nodeConst1 / 16 );
	let nodeConst5 = ( nodeConst1 - ( nodeConst4 * 16 ) );
	nodeVar0 = textureLoad( nodeUniform0, vec2<i32>( nodeConst0, nodeConst1 ), u32( 0u ) );
	let nodeConst6 = nodeVar0;
	nodeVar1 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst3 + 96 ), nodeConst1 ), u32( 0u ) );
	let nodeConst7 = nodeVar1.w;
	nodeVar2 = nodeConst6;

	if ( ( nodeConst7 < 0.5 ) ) {

		nodeVar3 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar4 = 0.0;

		for ( var i : i32 = 0; i < 3; i ++ ) {

			for ( var j : i32 = 0; j < 3; j ++ ) {

				for ( var k : i32 = 0; k < 3; k ++ ) {

					let nodeConst8 = ( i - 1 );
					let nodeConst9 = ( j - 1 );
					let nodeConst10 = ( k - 1 );
					let nodeConst11 = ( nodeConst3 + nodeConst8 );
					let nodeConst12 = ( nodeConst4 + nodeConst9 );
					let nodeConst13 = ( nodeConst5 + nodeConst10 );

					if ( ( ( ( ( ( ( nodeConst11 >= 0 ) && ( nodeConst11 < 16 ) ) && ( nodeConst12 >= 0 ) ) && ( nodeConst12 < 16 ) ) && ( nodeConst13 >= 0 ) ) && ( nodeConst13 < 16 ) ) ) {

						let nodeConst14 = ( ( nodeConst12 * 16 ) + nodeConst13 );
						nodeVar5 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst11 + 96 ), nodeConst14 ), u32( 0u ) );

						if ( ( nodeVar5.w > 0.5 ) ) {

							nodeVar6 = textureLoad( nodeUniform0, vec2<i32>( ( ( nodeConst2 * 16 ) + nodeConst11 ), nodeConst14 ), u32( 0u ) );
							let nodeConst15 = ( 1.0 / max( ( ( abs( f32( nodeConst8 ) ) + abs( f32( nodeConst9 ) ) ) + abs( f32( nodeConst10 ) ) ), 1.0 ) );
							nodeVar3 = ( nodeVar3 + ( nodeVar6 * vec4<f32>( nodeConst15 ) ) );
							nodeVar4 = ( nodeVar4 + nodeConst15 );
							

						}

						

					}


				}

			}

		}


		if ( ( nodeVar4 > 0.0 ) ) {

			nodeVar2 = ( nodeVar3 / vec4<f32>( nodeVar4 ) );

			if ( ( nodeConst2 == 6 ) ) {

				nodeVar2.w = 1.0;
				

			}

			

		} else {

			nodeVar2 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
			

		}

		

	}


	// result

	output.color = nodeVar2;

	return output;

}
