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
@binding( 0 ) @group( 1 ) var nodeUniform0 : texture_depth_2d;
@binding( 4 ) @group( 1 ) var nodeUniform8_sampler : sampler_comparison;
@binding( 5 ) @group( 1 ) var nodeUniform8 : texture_depth_2d;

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
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform6 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : f32
};
@binding( 1 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform7 : mat4x4<f32>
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
	nodeVar3 = textureDimensions( nodeUniform0, u32( 0 ) );
	nodeVar2 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar3 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar3 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst0 = nodeVar2;
	let nodeConst1 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVarying0.x, ( 1.0 - nodeVarying0.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst0 ), 1.0 ) );
	let nodeConst2 = ( nodeConst1.xyz / vec3<f32>( nodeConst1.w ) );
	var nodeVar4 : vec4<f32> = ( object.nodeUniform2 * vec4<f32>( nodeConst2, 1.0 ) );
	nodeVar5 = -10000.0;

	for ( var i : i32 = 0; i < 6; i ++ ) {

		nodeVar5 = max( nodeVar5, ( dot( object.nodeUniform3, NodeBuffer_919.value[ i ].xyz ) + NodeBuffer_920.value[ i ].x ) );

	}

	nodeVar6 = object.nodeUniform3;

	if ( ( nodeVar5 < 0.0 ) ) {


		for ( var i : i32 = 0; i < 6; i ++ ) {


			if ( ( ( dot( nodeVar4, vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ) ) + NodeBuffer_920.value[ i ].x ) > 0.0 ) ) {

				let nodeConst3 = ( nodeVar4 - vec4<f32>( object.nodeUniform3, 1.0 ) );
				nodeVar4 = ( vec4<f32>( object.nodeUniform3, 1.0 ) + ( vec4<f32>( ( - ( ( dot( object.nodeUniform3, NodeBuffer_919.value[ i ].xyz ) + NodeBuffer_920.value[ i ].x ) / dot( vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ), nodeConst3 ) ) ) ) * nodeConst3 ) );
				

			}


		}

		

	} else {

		let nodeConst4 = ( nodeVar4 - vec4<f32>( object.nodeUniform3, 1.0 ) );
		nodeVar7 = 10000.0;

		for ( var i : i32 = 0; i < 6; i ++ ) {

			let nodeConst5 = ( - ( ( dot( object.nodeUniform3, NodeBuffer_919.value[ i ].xyz ) + NodeBuffer_920.value[ i ].x ) / dot( vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ), nodeConst4 ) ) );

			if ( ( ( nodeConst5 < nodeVar7 ) && ( nodeConst5 > 0.0 ) ) ) {

				nodeVar7 = nodeConst5;
				

			}


		}


		if ( ( nodeVar7 == 10000.0 ) ) {

			nodeVar1 = true;
			

		} else {

			nodeVar6 = ( vec4<f32>( object.nodeUniform3, 1.0 ) + ( vec4<f32>( ( nodeVar7 + 0.001 ) ) * nodeConst4 ) ).xyz;
			nodeVar8 = -10000.0;

			for ( var i : i32 = 0; i < 6; i ++ ) {

				nodeVar8 = max( nodeVar8, ( dot( nodeVar4, vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ) ) + NodeBuffer_920.value[ i ].x ) );

			}


			if ( ( nodeVar8 >= 0.0 ) ) {

				nodeVar9 = 10000.0;

				for ( var i : i32 = 0; i < 6; i ++ ) {


					if ( ( ( dot( nodeVar4, vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ) ) + NodeBuffer_920.value[ i ].x ) > 0.0 ) ) {

						let nodeConst6 = ( - ( ( dot( nodeVar6, NodeBuffer_919.value[ i ].xyz ) + NodeBuffer_920.value[ i ].x ) / dot( vec4<f32>( NodeBuffer_919.value[ i ].xyz, 1.0 ), nodeConst4 ) ) );

						if ( ( ( nodeConst6 < nodeVar9 ) && ( nodeConst6 > 0.0 ) ) ) {

							nodeVar9 = nodeConst6;
							

						}

						

					}


				}


				if ( ( nodeVar9 < distance( nodeVar4, vec4<f32>( nodeVar6, 1.0 ) ) ) ) {

					nodeVar4 = ( vec4<f32>( nodeVar6, 1.0 ) + ( vec4<f32>( nodeVar9 ) * nodeConst4 ) );
					

				}

				

			}

			

		}

		

	}


	if ( ( nodeVar1 == false ) ) {

		nodeVar10 = 0.0;
		let nodeConst7 = interleavedGradientNoise( fragCoord.xy );
		let nodeConst8 = round( ( object.nodeUniform6 + ( ( ( object.nodeUniform6 / 8.0 ) + 2.0 ) * nodeConst7 ) ) );
		let nodeConst9 = u32( nodeConst8 );

		for ( var i : i32 = 0; i < i32( nodeConst9 ); i ++ ) {

			let nodeConst10 = mix( vec4<f32>( nodeVar6, 1.0 ), nodeVar4, ( f32( i ) / nodeConst8 ) );
			let nodeConst11 = ( render.nodeUniform7 * nodeConst10 );
			let nodeConst12 = ( nodeConst11.xyz / vec3<f32>( nodeConst11.w ) );
			let nodeConst13 = vec3<f32>( nodeConst12.x, ( 1.0 - nodeConst12.y ), nodeConst12.z );
			var nodeVar11 : vec2<f32> = vec2<f32>( 1.0, 0.0 );

			if ( ( ( ( ( ( ( ( nodeConst13.x >= 0.0 ) && ( nodeConst13.x <= 1.0 ) ) && ( nodeConst13.y >= 0.0 ) ) && ( nodeConst13.y <= 1.0 ) ) && ( nodeConst13.z >= 0.0 ) ) && ( nodeConst13.z <= 1.0 ) ) == true ) ) {

				nodeVar12 = textureSampleCompare( nodeUniform8, nodeUniform8_sampler, nodeConst13.xy, nodeConst13.z );
				nodeVar11 = vec2<f32>( ( 1.0 - nodeVar12 ), ( - ( ( object.nodeUniform9 * object.nodeUniform10 ) / ( ( ( object.nodeUniform10 - object.nodeUniform9 ) * nodeConst13.z ) - object.nodeUniform10 ) ) ) );
				

			}

			let nodeConst14 = ( 1.0 - nodeVar11.x );
			nodeVar10 = ( nodeVar10 + ( ( nodeConst14 * ( distance( vec4<f32>( nodeVar6, 1.0 ), nodeVar4 ) * ( object.nodeUniform11 / 100.0 ) ) ) * pow( ( 1.0 - ( nodeVar11.y / object.nodeUniform10 ) ), object.nodeUniform12 ) ) );

		}

		nodeVar10 = ( nodeVar10 / nodeConst8 );
		nodeVar0 = vec4<f32>( vec3<f32>( clamp( ( 1.0 - exp( ( - nodeVar10 ) ) ), 0.0, object.nodeUniform13 ) ), nodeConst0 );
		

	}


	// result

	output.color = nodeVar0;

	return output;

}
