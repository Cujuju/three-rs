// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_storage_2d<rgba16float, write>;
@binding( 1 ) @group( 0 ) var nodeUniform1_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform1 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform2 : texture_storage_2d<rgba16float, read>;

// vars
var<private> nodeVar0 : vec2<u32>;
var<private> nodeVar1 : vec2<i32>;
var<private> nodeVar2 : vec2<i32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : vec2<f32>;
var<private> nodeVar34 : vec2<i32>;
var<private> nodeVar35 : vec2<f32>;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : vec4<f32>;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : vec4<f32>;

// codes


@compute @workgroup_size( 8, 8, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32>,
	@builtin( subgroup_size ) subgroupSize : u32 ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 8 * numWorkgroups.x )
		+ globalId.z * ( 8 * numWorkgroups.x ) * ( 8 * numWorkgroups.y );

	// flow
	// code


	// flow -> Gutter Fill / Pull
	nodeVar0 = globalId.xy;

	if ( ( ( nodeVar0.x < textureDimensions( nodeUniform0 ).x ) && ( nodeVar0.y < textureDimensions( nodeUniform0 ).y ) ) ) {

		nodeVar1 = vec2<i32>( ( ( nodeVar0 * textureDimensions( nodeUniform1, 0 ) ) / textureDimensions( nodeUniform0 ) ) );
		nodeVar2 = vec2<i32>( ( ( ( nodeVar0 + vec2<u32>( u32( 1.0 ) ) ) * textureDimensions( nodeUniform1, 0 ) ) / textureDimensions( nodeUniform0 ) ) );
		nodeVar3 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar4 = textureLoad( nodeUniform1, nodeVar1, u32( 0u ) );
		nodeVar5 = nodeVar4;

		if ( ( nodeVar5.w > 0.0 ) ) {

			nodeVar6 = 1.0;

		} else {

			nodeVar6 = 0.0;

		}

		nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar5.xyz * vec3<f32>( nodeVar6 ) ), nodeVar6 ) );
		nodeVar7 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 1, 0 ) ), u32( 0u ) );
		nodeVar8 = nodeVar7;

		if ( ( nodeVar8.w > 0.0 ) ) {

			nodeVar9 = 1.0;

		} else {

			nodeVar9 = 0.0;

		}

		nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar8.xyz * vec3<f32>( nodeVar9 ) ), nodeVar9 ) );
		nodeVar10 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 0, 1 ) ), u32( 0u ) );
		nodeVar11 = nodeVar10;

		if ( ( nodeVar11.w > 0.0 ) ) {

			nodeVar12 = 1.0;

		} else {

			nodeVar12 = 0.0;

		}

		nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar11.xyz * vec3<f32>( nodeVar12 ) ), nodeVar12 ) );
		nodeVar13 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 1, 1 ) ), u32( 0u ) );
		nodeVar14 = nodeVar13;

		if ( ( nodeVar14.w > 0.0 ) ) {

			nodeVar15 = 1.0;

		} else {

			nodeVar15 = 0.0;

		}

		nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar14.xyz * vec3<f32>( nodeVar15 ) ), nodeVar15 ) );

		if ( ( ( textureDimensions( nodeUniform1, 0 ).x != ( textureDimensions( nodeUniform0 ).x * 2u ) ) || ( textureDimensions( nodeUniform1, 0 ).y != ( textureDimensions( nodeUniform0 ).y * 2u ) ) ) ) {


			if ( ( ( ( nodeVar1.x + 2 ) < nodeVar2.x ) && ( ( nodeVar1.y + 0 ) < nodeVar2.y ) ) ) {

				nodeVar16 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 2, 0 ) ), u32( 0u ) );
				nodeVar17 = nodeVar16;

				if ( ( nodeVar17.w > 0.0 ) ) {

					nodeVar18 = 1.0;

				} else {

					nodeVar18 = 0.0;

				}

				nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar17.xyz * vec3<f32>( nodeVar18 ) ), nodeVar18 ) );
				

			}


			if ( ( ( ( nodeVar1.x + 2 ) < nodeVar2.x ) && ( ( nodeVar1.y + 1 ) < nodeVar2.y ) ) ) {

				nodeVar19 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 2, 1 ) ), u32( 0u ) );
				nodeVar20 = nodeVar19;

				if ( ( nodeVar20.w > 0.0 ) ) {

					nodeVar21 = 1.0;

				} else {

					nodeVar21 = 0.0;

				}

				nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar20.xyz * vec3<f32>( nodeVar21 ) ), nodeVar21 ) );
				

			}


			if ( ( ( ( nodeVar1.x + 0 ) < nodeVar2.x ) && ( ( nodeVar1.y + 2 ) < nodeVar2.y ) ) ) {

				nodeVar22 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 0, 2 ) ), u32( 0u ) );
				nodeVar23 = nodeVar22;

				if ( ( nodeVar23.w > 0.0 ) ) {

					nodeVar24 = 1.0;

				} else {

					nodeVar24 = 0.0;

				}

				nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar23.xyz * vec3<f32>( nodeVar24 ) ), nodeVar24 ) );
				

			}


			if ( ( ( ( nodeVar1.x + 1 ) < nodeVar2.x ) && ( ( nodeVar1.y + 2 ) < nodeVar2.y ) ) ) {

				nodeVar25 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 1, 2 ) ), u32( 0u ) );
				nodeVar26 = nodeVar25;

				if ( ( nodeVar26.w > 0.0 ) ) {

					nodeVar27 = 1.0;

				} else {

					nodeVar27 = 0.0;

				}

				nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar26.xyz * vec3<f32>( nodeVar27 ) ), nodeVar27 ) );
				

			}


			if ( ( ( ( nodeVar1.x + 2 ) < nodeVar2.x ) && ( ( nodeVar1.y + 2 ) < nodeVar2.y ) ) ) {

				nodeVar28 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 2, 2 ) ), u32( 0u ) );
				nodeVar29 = nodeVar28;

				if ( ( nodeVar29.w > 0.0 ) ) {

					nodeVar30 = 1.0;

				} else {

					nodeVar30 = 0.0;

				}

				nodeVar3 = ( nodeVar3 + vec4<f32>( ( nodeVar29.xyz * vec3<f32>( nodeVar30 ) ), nodeVar30 ) );
				

			}

			

		}


		if ( ( nodeVar3.w > 0.0 ) ) {

			nodeVar31 = 1.0;

		} else {

			nodeVar31 = 0.0;

		}

		nodeVar32 = vec4<f32>( ( ( nodeVar3.xyz / vec3<f32>( max( nodeVar3.w, 1e-8 ) ) ) * vec3<f32>( nodeVar31 ) ), nodeVar31 );

		if ( ( nodeVar32.w == 0.0 ) ) {

			nodeVar33 = ( ( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 0.5 ) ) * ( vec2<f32>( textureDimensions( nodeUniform2 ) ) / vec2<f32>( textureDimensions( nodeUniform0 ) ) ) ) - vec2<f32>( 0.5 ) );
			nodeVar34 = vec2<i32>( floor( nodeVar33 ) );
			nodeVar35 = fract( nodeVar33 );
			nodeVar36 = textureLoad( nodeUniform2, clamp( ( nodeVar34 + vec2<i32>( 0, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2 ) ) - vec2<i32>( i32( 1.0 ) ) ) ) );
			nodeVar37 = textureLoad( nodeUniform2, clamp( ( nodeVar34 + vec2<i32>( 1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2 ) ) - vec2<i32>( i32( 1.0 ) ) ) ) );
			nodeVar38 = textureLoad( nodeUniform2, clamp( ( nodeVar34 + vec2<i32>( 0, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2 ) ) - vec2<i32>( i32( 1.0 ) ) ) ) );
			nodeVar39 = textureLoad( nodeUniform2, clamp( ( nodeVar34 + vec2<i32>( 1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2 ) ) - vec2<i32>( i32( 1.0 ) ) ) ) );
			nodeVar32 = vec4<f32>( mix( mix( nodeVar36.xyz, nodeVar37.xyz, nodeVar35.x ), mix( nodeVar38.xyz, nodeVar39.xyz, nodeVar35.x ), nodeVar35.y ), 0.0 );
			

		}

		textureStore( nodeUniform0, nodeVar0, nodeVar32 );
		

	}


	

}
