// Three.js r187dev - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: vec4<f32>
};
var<private> output : OutputStruct;

// uniforms
@binding( 1 ) @group( 1 ) var nodeUniform1 : texture_depth_2d;
@binding( 4 ) @group( 1 ) var nodeUniform10_sampler : sampler_comparison;
@binding( 5 ) @group( 1 ) var nodeUniform10 : texture_depth_2d;

struct NodeBuffer_919Struct {
	value : array< vec4<f32>, 6 >
};
@binding( 2 ) @group( 1 )
var<uniform> NodeBuffer_919 : NodeBuffer_919Struct;

struct NodeBuffer_920Struct {
	value : array< vec4<f32>, 6 >
};
@binding( 3 ) @group( 1 )
var<uniform> NodeBuffer_920 : NodeBuffer_920Struct;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : mat4x4<f32>,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform5 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform9 : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec2<u32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar12 : f32;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn interleavedGradientNoise ( position : vec2<f32> ) -> f32 {




	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );
	var nodeVar1 : bool = false;
	nodeVar3 = textureDimensions( nodeUniform1, u32( 0 ) );
	nodeVar2 = textureLoad( nodeUniform1, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar3 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar3 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst0 = ( - ( pow( 2.718281828459045, ( nodeVar2 * log( ( object.nodeUniform2 / object.nodeUniform0 ) ) ) ) * object.nodeUniform0 ) );
	let nodeConst1 = ( ( ( object.nodeUniform0 + nodeConst0 ) * object.nodeUniform2 ) / ( ( object.nodeUniform2 - object.nodeUniform0 ) * nodeConst0 ) );
	let nodeConst2 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVarying0.x, ( 1.0 - nodeVarying0.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst1 ), 1.0 ) );
	let nodeConst3 = ( nodeConst2.xyz / vec3<f32>( nodeConst2.w ) );
	var nodeVar4 : vec4<f32> = ( object.nodeUniform4 * vec4<f32>( nodeConst3, 1.0 ) );
	nodeVar5 = -10000.0;

	for ( var i : i32 = 0; i < 6; i ++ ) {

		nodeVar5 = max( nodeVar5, ( dot( object.nodeUniform5, NodeBuffer_919.value[ i ].xyz ) + NodeBuffer_920.value[ i ].x ) );

	}

	nodeVar6 = object.nodeUniform5;

	if ( ( nodeVar5 < 0.0 ) ) {


		for ( var i : i32 = 0; i < 6; i ++ ) {


			if ( ( ( dot( nodeVar4, vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ) ) + NodeBuffer_920.value[ i ].x ) > 0.0 ) ) {

				let nodeConst4 = ( nodeVar4 - vec4<f32>( object.nodeUniform5, 1.0 ) );
				nodeVar4 = ( vec4<f32>( object.nodeUniform5, 1.0 ) + ( vec4<f32>( ( - ( ( dot( object.nodeUniform5, NodeBuffer_919.value[ i ].xyz ) + NodeBuffer_920.value[ i ].x ) / dot( vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ), nodeConst4 ) ) ) ) * nodeConst4 ) );


			}


		}



	} else {

		let nodeConst5 = ( nodeVar4 - vec4<f32>( object.nodeUniform5, 1.0 ) );
		nodeVar7 = 10000.0;

		for ( var i : i32 = 0; i < 6; i ++ ) {

			let nodeConst6 = ( - ( ( dot( object.nodeUniform5, NodeBuffer_919.value[ i ].xyz ) + NodeBuffer_920.value[ i ].x ) / dot( vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ), nodeConst5 ) ) );

			if ( ( ( nodeConst6 < nodeVar7 ) && ( nodeConst6 > 0.0 ) ) ) {

				nodeVar7 = nodeConst6;


			}


		}


		if ( ( nodeVar7 == 10000.0 ) ) {

			nodeVar1 = true;


		} else {

			nodeVar6 = ( vec4<f32>( object.nodeUniform5, 1.0 ) + ( vec4<f32>( ( nodeVar7 + 0.001 ) ) * nodeConst5 ) ).xyz;
			nodeVar8 = -10000.0;

			for ( var i : i32 = 0; i < 6; i ++ ) {

				nodeVar8 = max( nodeVar8, ( dot( nodeVar4, vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ) ) + NodeBuffer_920.value[ i ].x ) );

			}


			if ( ( nodeVar8 >= 0.0 ) ) {

				nodeVar9 = 10000.0;

				for ( var i : i32 = 0; i < 6; i ++ ) {


					if ( ( ( dot( nodeVar4, vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ) ) + NodeBuffer_920.value[ i ].x ) > 0.0 ) ) {

						let nodeConst7 = ( - ( ( dot( nodeVar6, NodeBuffer_919.value[ i ].xyz ) + NodeBuffer_920.value[ i ].x ) / dot( vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ), nodeConst5 ) ) );

						if ( ( ( nodeConst7 < nodeVar9 ) && ( nodeConst7 > 0.0 ) ) ) {

							nodeVar9 = nodeConst7;


						}



					}


				}


				if ( ( nodeVar9 < distance( nodeVar4, vec4<f32>( nodeVar6, 1.0 ) ) ) ) {

					nodeVar4 = ( vec4<f32>( nodeVar6, 1.0 ) + ( vec4<f32>( nodeVar9 ) * nodeConst5 ) );


				}



			}



		}



	}


	if ( ( nodeVar1 == false ) ) {

		nodeVar10 = 0.0;
		let nodeConst8 = interleavedGradientNoise( fragCoord.xy );
		let nodeConst9 = round( ( object.nodeUniform8 + ( ( ( object.nodeUniform8 / 8.0 ) + 2.0 ) * nodeConst8 ) ) );
		let nodeConst10 = u32( nodeConst9 );

		for ( var i : i32 = 0; i < i32( nodeConst10 ); i ++ ) {

			let nodeConst11 = mix( vec4<f32>( nodeVar6, 1.0 ), nodeVar4, ( f32( i ) / nodeConst9 ) );
			let nodeConst12 = ( render.nodeUniform9 * nodeConst11 );
			let nodeConst13 = ( nodeConst12.xyz / vec3<f32>( nodeConst12.w ) );
			let nodeConst14 = vec3<f32>( nodeConst13.x, ( 1.0 - nodeConst13.y ), nodeConst13.z );
			var nodeVar11 : vec2<f32> = vec2<f32>( 1.0, 0.0 );

			if ( ( ( ( ( ( ( ( nodeConst14.x >= 0.0 ) && ( nodeConst14.x <= 1.0 ) ) && ( nodeConst14.y >= 0.0 ) ) && ( nodeConst14.y <= 1.0 ) ) && ( nodeConst14.z >= 0.0 ) ) && ( nodeConst14.z <= 1.0 ) ) == true ) ) {

				nodeVar12 = textureSampleCompare( nodeUniform10, nodeUniform10_sampler, nodeConst14.xy, nodeConst14.z );
				nodeVar11 = vec2<f32>( ( 1.0 - nodeVar12 ), ( - ( ( object.nodeUniform11 * object.nodeUniform12 ) / ( ( ( object.nodeUniform12 - object.nodeUniform11 ) * nodeConst14.z ) - object.nodeUniform12 ) ) ) );


			}

			let nodeConst15 = ( 1.0 - nodeVar11.x );
			nodeVar10 = ( nodeVar10 + ( ( nodeConst15 * ( distance( vec4<f32>( nodeVar6, 1.0 ), nodeVar4 ) * ( object.nodeUniform13 / 100.0 ) ) ) * pow( ( 1.0 - ( nodeVar11.y / object.nodeUniform12 ) ), object.nodeUniform14 ) ) );

		}

		nodeVar10 = ( nodeVar10 / nodeConst9 );
		nodeVar0 = vec4<f32>( vec3<f32>( clamp( ( 1.0 - exp( ( - nodeVar10 ) ) ), 0.0, object.nodeUniform15 ) ), nodeConst1 );


	}


	// result

	output.color = nodeVar0;

	return output;

}
