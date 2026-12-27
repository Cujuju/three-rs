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
@binding( 2 ) @group( 0 ) var nodeUniform2 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : i32,
	nodeUniform3 : i32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;

// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}




@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = i32( fragCoord.xy.x );
	let nodeConst1 = i32( fragCoord.xy.y );
	let nodeConst2 = ( nodeConst0 / 16 );
	let nodeConst3 = ( nodeConst0 - ( nodeConst2 * 16 ) );
	let nodeConst4 = ( nodeConst1 - ( object.nodeUniform0 * 16 ) );
	nodeVar0 = textureLoad( nodeUniform1, vec2<i32>( nodeConst3, nodeConst1 ), u32( 0u ) );
	let nodeConst5 = nodeVar0.x;
	nodeVar1 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

	if ( ( nodeConst5 > 0.5 ) ) {

		let nodeConst6 = f32( ( ( nodeConst4 * 16 ) + nodeConst3 ) );
		let nodeConst7 = ( f32( ( object.nodeUniform0 * 256 ) ) + nodeConst6 );
		nodeVar2 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

		for ( var i : i32 = 0; i < 512; i ++ ) {

			let nodeConst8 = f32( i );
			let nodeConst9 = ( ( nodeConst6 * 512.0 ) + nodeConst8 );
			let nodeConst10 = floor( ( nodeConst9 / 512.0 ) );
			nodeVar3 = textureLoad( nodeUniform2, vec2<i32>( i32( ( nodeConst9 - ( nodeConst10 * 512.0 ) ) ), i32( nodeConst10 ) ), u32( 0u ) );
			let nodeConst11 = nodeVar3.xyz;
			let nodeConst12 = ( 1.0 - ( ( ( nodeConst8 * 2.0 ) + 1.0 ) / 512.0 ) );
			let nodeConst13 = sqrt( max( ( 1.0 - ( nodeConst12 * nodeConst12 ) ), 0.0 ) );
			let nodeConst14 = ( fract( ( ( nodeConst8 * 0.6180339887 ) + fn5( ( ( u32( nodeConst7 ) * 7u ) + ( u32( object.nodeUniform3 ) * 7919u ) ) ) ) ) * 6.283185307179586 );
			let nodeConst15 = vec3<f32>( ( nodeConst13 * cos( nodeConst14 ) ), ( nodeConst13 * sin( nodeConst14 ) ), nodeConst12 );
			let nodeConst16 = ( fn5( ( ( ( u32( nodeConst7 ) * 13u ) + ( u32( object.nodeUniform3 ) * 104729u ) ) + 3u ) ) * 6.283185307179586 );
			let nodeConst17 = cos( nodeConst16 );
			let nodeConst18 = sin( nodeConst16 );
			let nodeConst19 = vec3<f32>( nodeConst15.x, ( ( nodeConst15.y * nodeConst17 ) - ( nodeConst15.z * nodeConst18 ) ), ( ( nodeConst15.y * nodeConst18 ) + ( nodeConst15.z * nodeConst17 ) ) );

			if ( ( nodeConst2 == 0 ) ) {

				nodeVar2 = ( nodeVar2 + vec4<f32>( ( nodeConst11 * vec3<f32>( 0.282095 ) ), ( nodeConst11.x * ( nodeConst19.y * 0.488603 ) ) ) );
				

			} else {


				if ( ( nodeConst2 == 1 ) ) {

					nodeVar2 = ( nodeVar2 + vec4<f32>( ( nodeConst11.yz * vec2<f32>( ( nodeConst19.y * 0.488603 ) ) ), ( nodeConst11.xy * vec2<f32>( ( nodeConst19.z * 0.488603 ) ) ) ) );
					

				} else {


					if ( ( nodeConst2 == 2 ) ) {

						nodeVar2 = ( nodeVar2 + vec4<f32>( ( nodeConst11.z * ( nodeConst19.z * 0.488603 ) ), ( nodeConst11 * vec3<f32>( ( nodeConst19.x * 0.488603 ) ) ) ) );
						

					} else {


						if ( ( nodeConst2 == 3 ) ) {

							nodeVar2 = ( nodeVar2 + vec4<f32>( ( nodeConst11 * vec3<f32>( ( ( nodeConst19.x * nodeConst19.y ) * 1.092548 ) ) ), ( nodeConst11.x * ( ( nodeConst19.y * nodeConst19.z ) * 1.092548 ) ) ) );
							

						} else {


							if ( ( nodeConst2 == 4 ) ) {

								nodeVar2 = ( nodeVar2 + vec4<f32>( ( nodeConst11.yz * vec2<f32>( ( ( nodeConst19.y * nodeConst19.z ) * 1.092548 ) ) ), ( nodeConst11.xy * vec2<f32>( ( ( ( ( nodeConst19.z * nodeConst19.z ) * 3.0 ) - 1.0 ) * 0.315392 ) ) ) ) );
								

							} else {


								if ( ( nodeConst2 == 5 ) ) {

									nodeVar2 = ( nodeVar2 + vec4<f32>( ( nodeConst11.z * ( ( ( ( nodeConst19.z * nodeConst19.z ) * 3.0 ) - 1.0 ) * 0.315392 ) ), ( nodeConst11 * vec3<f32>( ( ( nodeConst19.x * nodeConst19.z ) * 1.092548 ) ) ) ) );
									

								} else {

									nodeVar2 = ( nodeVar2 + vec4<f32>( ( nodeConst11 * vec3<f32>( ( ( ( nodeConst19.x * nodeConst19.x ) - ( nodeConst19.y * nodeConst19.y ) ) * 0.546274 ) ) ), 0.0 ) );
									

								}

								

							}

							

						}

						

					}

					

				}

				

			}


		}

		nodeVar1 = ( nodeVar2 * vec4<f32>( 0.02454369260617026 ) );

		if ( ( nodeConst2 == 6 ) ) {

			nodeVar1.w = 1.0;
			

		}

		

	}


	// result

	output.color = nodeVar1;

	return output;

}
