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
@binding( 0 ) @group( 1 ) var nodeUniform0 : texture_2d<f32>;

struct renderStruct {
	nodeUniform1 : vec2<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform2 : f32,
	nodeUniform3 : u32,
	nodeUniform4 : f32
};
@binding( 1 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec2<u32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : u32;
var<private> nodeVar6 : u32;
var<private> nodeVar7 : u32;
var<private> nodeVar8 : u32;
var<private> nodeVar9 : u32;
var<private> nodeVar10 : u32;
var<private> nodeVar11 : u32;
var<private> nodeVar12 : u32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : u32;
var<private> nodeVar16 : u32;
var<private> nodeVar17 : u32;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}




@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( fragCoord.xy / render.nodeUniform1 );
	nodeVar1 = textureDimensions( nodeUniform0, u32( 0 ) );
	nodeVar0 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst0 ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );

	if ( ( object.nodeUniform2 == 0.0 ) ) {


		if ( ( nodeConst0.x < 0.5 ) ) {

			nodeVar4 = fn5( ( ( u32( fragCoord.xy.x ) + ( u32( fragCoord.xy.y ) * 4096u ) ) + ( object.nodeUniform3 * 16777259u ) ) );

		} else {

			nodeVar5 = 0u;
			let nodeConst1 = u32( fragCoord.xy.x );
			let nodeConst2 = ( ( nodeConst1 >> 0u ) & 1u );
			let nodeConst3 = u32( fragCoord.xy.y );
			let nodeConst4 = ( ( nodeConst3 >> 0u ) & 1u );
			nodeVar7 = ( ( ( ( nodeConst1 >> 1u ) * 2654435761u ) ^ ( ( nodeConst3 >> 1u ) * 2246822519u ) ) ^ ( 1u ^ 1663821227u ) );
			nodeVar7 = ( ( nodeVar7 ^ ( nodeVar7 >> 16u ) ) * 569420461u );
			nodeVar7 = ( ( nodeVar7 ^ ( nodeVar7 >> 15u ) ) * 1935289751u );
			let nodeConst5 = ( nodeVar7 ^ ( nodeVar7 >> 15u ) );

			if ( ( ( nodeConst5 & 4u ) != 0u ) ) {

				nodeVar6 = nodeConst2;

			} else {

				nodeVar6 = nodeConst4;

			}

			nodeVar5 = ( nodeVar5 | ( ( ( ( ( nodeConst2 ^ nodeConst4 ) << 1u ) | nodeVar6 ) ^ ( nodeConst5 & 3u ) ) << 30u ) );
			let nodeConst6 = ( ( nodeConst1 >> 1u ) & 1u );
			let nodeConst7 = ( ( nodeConst3 >> 1u ) & 1u );
			nodeVar9 = ( ( ( ( nodeConst1 >> 2u ) * 2654435761u ) ^ ( ( nodeConst3 >> 2u ) * 2246822519u ) ) ^ ( 1u ^ 3327642454u ) );
			nodeVar9 = ( ( nodeVar9 ^ ( nodeVar9 >> 16u ) ) * 569420461u );
			nodeVar9 = ( ( nodeVar9 ^ ( nodeVar9 >> 15u ) ) * 1935289751u );
			let nodeConst8 = ( nodeVar9 ^ ( nodeVar9 >> 15u ) );

			if ( ( ( nodeConst8 & 4u ) != 0u ) ) {

				nodeVar8 = nodeConst6;

			} else {

				nodeVar8 = nodeConst7;

			}

			nodeVar5 = ( nodeVar5 | ( ( ( ( ( nodeConst6 ^ nodeConst7 ) << 1u ) | nodeVar8 ) ^ ( nodeConst8 & 3u ) ) << 28u ) );
			let nodeConst9 = ( ( nodeConst1 >> 2u ) & 1u );
			let nodeConst10 = ( ( nodeConst3 >> 2u ) & 1u );
			nodeVar11 = ( ( ( ( nodeConst1 >> 3u ) * 2654435761u ) ^ ( ( nodeConst3 >> 3u ) * 2246822519u ) ) ^ ( 1u ^ 696496385u ) );
			nodeVar11 = ( ( nodeVar11 ^ ( nodeVar11 >> 16u ) ) * 569420461u );
			nodeVar11 = ( ( nodeVar11 ^ ( nodeVar11 >> 15u ) ) * 1935289751u );
			let nodeConst11 = ( nodeVar11 ^ ( nodeVar11 >> 15u ) );

			if ( ( ( nodeConst11 & 4u ) != 0u ) ) {

				nodeVar10 = nodeConst9;

			} else {

				nodeVar10 = nodeConst10;

			}

			nodeVar5 = ( nodeVar5 | ( ( ( ( ( nodeConst9 ^ nodeConst10 ) << 1u ) | nodeVar10 ) ^ ( nodeConst11 & 3u ) ) << 26u ) );
			nodeVar12 = ( ( ( ( nodeConst1 >> 3u ) * 2654435761u ) ^ ( ( nodeConst3 >> 3u ) * 2246822519u ) ) ^ ( 1u ^ 48610963u ) );
			nodeVar12 = ( ( nodeVar12 ^ ( nodeVar12 >> 16u ) ) * 569420461u );
			nodeVar12 = ( ( nodeVar12 ^ ( nodeVar12 >> 15u ) ) * 1935289751u );
			nodeVar4 = ( f32( ( ( ( nodeVar5 + ( nodeVar12 ^ ( nodeVar12 >> 15u ) ) ) + ( object.nodeUniform3 * 2654435769u ) ) >> 8u ) ) / 16777216.0 );

		}

		let nodeConst12 = vec2<f32>( ( ( fract( ( nodeConst0.x * 2.0 ) ) - 0.5 ) * ( ( render.nodeUniform1.x / render.nodeUniform1.y ) * 0.5 ) ), ( nodeConst0.y - 0.5 ) );
		let nodeConst13 = ( ( 0.3 * 0.3 ) - dot( nodeConst12, nodeConst12 ) );

		if ( ( nodeConst13 > 0.0 ) ) {

			nodeVar13 = ( ( max( dot( ( vec3<f32>( nodeConst12.x, ( - nodeConst12.y ), sqrt( max( nodeConst13, 0.0 ) ) ) / vec3<f32>( 0.3 ) ), normalize( vec3<f32>( -0.5, 0.6, 0.6 ) ) ), 0.0 ) * 0.9 ) + 0.03 );

		} else {

			nodeVar13 = ( fract( ( nodeConst0.x * 2.0 ) ) * 0.5 );

		}


		if ( ( nodeVar4 < nodeVar13 ) ) {

			nodeVar3 = 1.0;

		} else {

			nodeVar3 = 0.0;

		}

		nodeVar2 = nodeVar3;

	} else {


		if ( ( nodeConst0.x < 0.5 ) ) {

			nodeVar14 = fn5( ( ( u32( fragCoord.xy.x ) + ( u32( fragCoord.xy.y ) * 4096u ) ) + ( object.nodeUniform3 * 16777259u ) ) );

		} else {

			nodeVar5 = 0u;
			let nodeConst1 = u32( fragCoord.xy.x );
			let nodeConst2 = ( ( nodeConst1 >> 0u ) & 1u );
			let nodeConst3 = u32( fragCoord.xy.y );
			let nodeConst4 = ( ( nodeConst3 >> 0u ) & 1u );
			nodeVar7 = ( ( ( ( nodeConst1 >> 1u ) * 2654435761u ) ^ ( ( nodeConst3 >> 1u ) * 2246822519u ) ) ^ ( 1u ^ 1663821227u ) );
			nodeVar7 = ( ( nodeVar7 ^ ( nodeVar7 >> 16u ) ) * 569420461u );
			nodeVar7 = ( ( nodeVar7 ^ ( nodeVar7 >> 15u ) ) * 1935289751u );
			let nodeConst5 = ( nodeVar7 ^ ( nodeVar7 >> 15u ) );

			if ( ( ( nodeConst5 & 4u ) != 0u ) ) {

				nodeVar15 = nodeConst2;

			} else {

				nodeVar15 = nodeConst4;

			}

			nodeVar5 = ( nodeVar5 | ( ( ( ( ( nodeConst2 ^ nodeConst4 ) << 1u ) | nodeVar15 ) ^ ( nodeConst5 & 3u ) ) << 30u ) );
			let nodeConst6 = ( ( nodeConst1 >> 1u ) & 1u );
			let nodeConst7 = ( ( nodeConst3 >> 1u ) & 1u );
			nodeVar9 = ( ( ( ( nodeConst1 >> 2u ) * 2654435761u ) ^ ( ( nodeConst3 >> 2u ) * 2246822519u ) ) ^ ( 1u ^ 3327642454u ) );
			nodeVar9 = ( ( nodeVar9 ^ ( nodeVar9 >> 16u ) ) * 569420461u );
			nodeVar9 = ( ( nodeVar9 ^ ( nodeVar9 >> 15u ) ) * 1935289751u );
			let nodeConst8 = ( nodeVar9 ^ ( nodeVar9 >> 15u ) );

			if ( ( ( nodeConst8 & 4u ) != 0u ) ) {

				nodeVar16 = nodeConst6;

			} else {

				nodeVar16 = nodeConst7;

			}

			nodeVar5 = ( nodeVar5 | ( ( ( ( ( nodeConst6 ^ nodeConst7 ) << 1u ) | nodeVar16 ) ^ ( nodeConst8 & 3u ) ) << 28u ) );
			let nodeConst9 = ( ( nodeConst1 >> 2u ) & 1u );
			let nodeConst10 = ( ( nodeConst3 >> 2u ) & 1u );
			nodeVar11 = ( ( ( ( nodeConst1 >> 3u ) * 2654435761u ) ^ ( ( nodeConst3 >> 3u ) * 2246822519u ) ) ^ ( 1u ^ 696496385u ) );
			nodeVar11 = ( ( nodeVar11 ^ ( nodeVar11 >> 16u ) ) * 569420461u );
			nodeVar11 = ( ( nodeVar11 ^ ( nodeVar11 >> 15u ) ) * 1935289751u );
			let nodeConst11 = ( nodeVar11 ^ ( nodeVar11 >> 15u ) );

			if ( ( ( nodeConst11 & 4u ) != 0u ) ) {

				nodeVar17 = nodeConst9;

			} else {

				nodeVar17 = nodeConst10;

			}

			nodeVar5 = ( nodeVar5 | ( ( ( ( ( nodeConst9 ^ nodeConst10 ) << 1u ) | nodeVar17 ) ^ ( nodeConst11 & 3u ) ) << 26u ) );
			nodeVar12 = ( ( ( ( nodeConst1 >> 3u ) * 2654435761u ) ^ ( ( nodeConst3 >> 3u ) * 2246822519u ) ) ^ ( 1u ^ 48610963u ) );
			nodeVar12 = ( ( nodeVar12 ^ ( nodeVar12 >> 16u ) ) * 569420461u );
			nodeVar12 = ( ( nodeVar12 ^ ( nodeVar12 >> 15u ) ) * 1935289751u );
			nodeVar14 = ( f32( ( ( ( nodeVar5 + ( nodeVar12 ^ ( nodeVar12 >> 15u ) ) ) + ( object.nodeUniform3 * 2654435769u ) ) >> 8u ) ) / 16777216.0 );

		}

		nodeVar2 = nodeVar14;

	}


	// result

	output.color = vec4<f32>( mix( nodeVar0.x, nodeVar2, object.nodeUniform4 ), 0.0, 0.0, 1.0 );

	return output;

}
