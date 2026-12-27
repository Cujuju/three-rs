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
@binding( 2 ) @group( 0 ) var nodeUniform7 : texture_3d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform10 : texture_3d<f32>;
@binding( 4 ) @group( 0 ) var nodeUniform16_sampler : sampler;
@binding( 5 ) @group( 0 ) var nodeUniform16 : texture_3d<f32>;
@binding( 6 ) @group( 0 ) var nodeUniform17_sampler : sampler;
@binding( 7 ) @group( 0 ) var nodeUniform17 : texture_cube<f32>;

struct objectStruct {
	nodeUniform1 : i32,
	nodeUniform2 : i32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform8 : vec3<f32>,
	nodeUniform9 : f32,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : vec3<f32>,
	nodeUniform15 : vec3<f32>,
	nodeUniform18 : f32
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : i32;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec3<u32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : vec3<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec3<f32>;
var<private> nodeVar26 : vec3<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec3<u32>;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : vec3<f32>;
var<private> nodeVar32 : vec3<f32>;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : vec3<f32>;
var<private> nodeVar37 : vec4<f32>;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : vec3<f32>;
var<private> nodeVar42 : vec4<f32>;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : vec4<f32>;
var<private> nodeVar46 : vec4<f32>;
var<private> nodeVar47 : vec4<f32>;
var<private> nodeVar48 : vec4<f32>;
var<private> nodeVar49 : vec4<f32>;

// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}


fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_3d( coord : vec3f ) -> vec3f {

	return vec3f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y ),
		tsl_clampWrapping_float( coord.z )
	);

}



@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( ( i32( fragCoord.xy.y ) * 512 ) + i32( fragCoord.xy.x ) );
	let nodeConst1 = ( nodeConst0 / 512 );
	let nodeConst2 = ( nodeConst0 - ( nodeConst1 * 512 ) );
	let nodeConst3 = ( nodeConst1 / 16 );
	let nodeConst4 = ( nodeConst1 - ( nodeConst3 * 16 ) );
	nodeVar0 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( nodeConst1 < 256 ) ) {

		nodeVar1 = textureLoad( nodeUniform0, vec2<i32>( nodeConst4, ( ( object.nodeUniform1 * 16 ) + nodeConst3 ) ), u32( 0u ) );

		if ( ( nodeVar1.x > 0.5 ) ) {

			let nodeConst5 = f32( nodeConst2 );
			let nodeConst6 = ( 1.0 - ( ( ( nodeConst5 * 2.0 ) + 1.0 ) / 512.0 ) );
			let nodeConst7 = sqrt( max( ( 1.0 - ( nodeConst6 * nodeConst6 ) ), 0.0 ) );
			let nodeConst8 = f32( ( ( object.nodeUniform1 * 256 ) + nodeConst1 ) );
			let nodeConst9 = ( fract( ( ( nodeConst5 * 0.6180339887 ) + fn5( ( ( u32( nodeConst8 ) * 7u ) + ( u32( object.nodeUniform2 ) * 7919u ) ) ) ) ) * 6.283185307179586 );
			let nodeConst10 = vec3<f32>( ( nodeConst7 * cos( nodeConst9 ) ), ( nodeConst7 * sin( nodeConst9 ) ), nodeConst6 );
			let nodeConst11 = ( fn5( ( ( ( u32( nodeConst8 ) * 13u ) + ( u32( object.nodeUniform2 ) * 104729u ) ) + 3u ) ) * 6.283185307179586 );
			let nodeConst12 = cos( nodeConst11 );
			let nodeConst13 = sin( nodeConst11 );
			var nodeVar2 : vec3<f32> = vec3<f32>( nodeConst10.x, ( ( nodeConst10.y * nodeConst12 ) - ( nodeConst10.z * nodeConst13 ) ), ( ( nodeConst10.y * nodeConst13 ) + ( nodeConst10.z * nodeConst12 ) ) );
			nodeVar3 = 0.0;
			nodeVar4 = vec3<f32>( 0.0, 1.0, 0.0 );
			nodeVar5 = 0;
			nodeVar6 = vec3<f32>( 0.0, 0.0, 0.0 );
			let nodeConst14 = ( object.nodeUniform3 + ( ( vec3<f32>( f32( nodeConst4 ), f32( object.nodeUniform1 ), f32( nodeConst3 ) ) + vec3<f32>( 0.5 ) ) * object.nodeUniform4 ) );
			nodeVar7 = ( ( nodeConst14 - object.nodeUniform5 ) / vec3<f32>( 0.046875 ) );
			nodeVar8 = floor( nodeVar7 );

			if ( ( abs( nodeVar2.x ) < 0.000001 ) ) {

				nodeVar9 = 0.000001;

			} else {

				nodeVar9 = nodeVar2.x;

			}


			if ( ( abs( nodeVar2.y ) < 0.000001 ) ) {

				nodeVar10 = 0.000001;

			} else {

				nodeVar10 = nodeVar2.y;

			}


			if ( ( abs( nodeVar2.z ) < 0.000001 ) ) {

				nodeVar11 = 0.000001;

			} else {

				nodeVar11 = nodeVar2.z;

			}

			let nodeConst15 = vec3<f32>( nodeVar9, nodeVar10, nodeVar11 );
			let nodeConst16 = sign( nodeConst15 );
			let nodeConst17 = abs( ( vec3<f32>( 1.0 ) / nodeConst15 ) );
			nodeVar12 = ( ( ( nodeVar8 + max( nodeConst16, vec3<f32>( 0.0 ) ) ) - nodeVar7 ) / nodeConst15 );

			for ( var i : i32 = 0; i < 198; i ++ ) {


				if ( ( ( ( ( ( ( nodeVar8.x < 0.0 ) || ( nodeVar8.y < 0.0 ) ) || ( nodeVar8.z < 0.0 ) ) || ( nodeVar8.x >= object.nodeUniform6.x ) ) || ( nodeVar8.y >= object.nodeUniform6.y ) ) || ( nodeVar8.z >= object.nodeUniform6.z ) ) ) {

					break;
					

				}

				nodeVar14 = textureDimensions( nodeUniform7, u32( 0.0 ) );
				nodeVar13 = textureLoad( nodeUniform7, vec3<u32>( clamp( floor( tsl_coord_clampS_clampT_3d( ( ( nodeVar8 + vec3<f32>( 0.5 ) ) / object.nodeUniform6 ) ) * vec3<f32>( nodeVar14 ) ), vec3<f32>( 0 ), vec3<f32>( nodeVar14 - vec3<u32>( 1, 1, 1 ) ) ) ), u32( 0.0 ) );
				let nodeConst18 = nodeVar13;

				if ( ( nodeConst18.w > 0.5 ) ) {

					nodeVar5 = 1;
					nodeVar6 = nodeConst18.xyz;
					break;
					

				}

				let nodeConst19 = ( ( nodeVar12.x < nodeVar12.y ) && ( nodeVar12.x < nodeVar12.z ) );

				if ( nodeConst19 ) {

					nodeVar15 = 1.0;

				} else {

					nodeVar15 = 0.0;

				}

				let nodeConst20 = ( ( ! nodeConst19 ) && ( nodeVar12.y < nodeVar12.z ) );

				if ( nodeConst20 ) {

					nodeVar16 = 1.0;

				} else {

					nodeVar16 = 0.0;

				}


				if ( ( nodeConst19 || nodeConst20 ) ) {

					nodeVar17 = 0.0;

				} else {

					nodeVar17 = 1.0;

				}

				let nodeConst21 = vec3<f32>( nodeVar15, nodeVar16, nodeVar17 );
				nodeVar3 = ( dot( nodeVar12, nodeConst21 ) * 0.046875 );
				nodeVar4 = ( - ( nodeConst16 * nodeConst21 ) );
				nodeVar8 = ( nodeVar8 + ( nodeConst16 * nodeConst21 ) );
				nodeVar12 = ( nodeVar12 + ( nodeConst17 * nodeConst21 ) );

			}

			nodeVar18 = vec3<f32>( 0.0, 0.0, 0.0 );

			if ( ( nodeVar5 == 1 ) ) {

				nodeVar14 = textureDimensions( nodeUniform7, u32( 0.0 ) );
				nodeVar19 = textureLoad( nodeUniform7, vec3<u32>( clamp( floor( tsl_coord_clampS_clampT_3d( ( ( ( nodeVar8 - vec3<f32>( 1.0, 0.0, 0.0 ) ) + vec3<f32>( 0.5 ) ) / object.nodeUniform6 ) ) * vec3<f32>( nodeVar14 ) ), vec3<f32>( 0 ), vec3<f32>( nodeVar14 - vec3<u32>( 1, 1, 1 ) ) ) ), u32( 0.0 ) );
				nodeVar20 = textureLoad( nodeUniform7, vec3<u32>( clamp( floor( tsl_coord_clampS_clampT_3d( ( ( ( nodeVar8 + vec3<f32>( 1.0, 0.0, 0.0 ) ) + vec3<f32>( 0.5 ) ) / object.nodeUniform6 ) ) * vec3<f32>( nodeVar14 ) ), vec3<f32>( 0 ), vec3<f32>( nodeVar14 - vec3<u32>( 1, 1, 1 ) ) ) ), u32( 0.0 ) );
				nodeVar21 = textureLoad( nodeUniform7, vec3<u32>( clamp( floor( tsl_coord_clampS_clampT_3d( ( ( ( nodeVar8 - vec3<f32>( 0.0, 1.0, 0.0 ) ) + vec3<f32>( 0.5 ) ) / object.nodeUniform6 ) ) * vec3<f32>( nodeVar14 ) ), vec3<f32>( 0 ), vec3<f32>( nodeVar14 - vec3<u32>( 1, 1, 1 ) ) ) ), u32( 0.0 ) );
				nodeVar22 = textureLoad( nodeUniform7, vec3<u32>( clamp( floor( tsl_coord_clampS_clampT_3d( ( ( ( nodeVar8 + vec3<f32>( 0.0, 1.0, 0.0 ) ) + vec3<f32>( 0.5 ) ) / object.nodeUniform6 ) ) * vec3<f32>( nodeVar14 ) ), vec3<f32>( 0 ), vec3<f32>( nodeVar14 - vec3<u32>( 1, 1, 1 ) ) ) ), u32( 0.0 ) );
				nodeVar23 = textureLoad( nodeUniform7, vec3<u32>( clamp( floor( tsl_coord_clampS_clampT_3d( ( ( ( nodeVar8 - vec3<f32>( 0.0, 0.0, 1.0 ) ) + vec3<f32>( 0.5 ) ) / object.nodeUniform6 ) ) * vec3<f32>( nodeVar14 ) ), vec3<f32>( 0 ), vec3<f32>( nodeVar14 - vec3<u32>( 1, 1, 1 ) ) ) ), u32( 0.0 ) );
				nodeVar24 = textureLoad( nodeUniform7, vec3<u32>( clamp( floor( tsl_coord_clampS_clampT_3d( ( ( ( nodeVar8 + vec3<f32>( 0.0, 0.0, 1.0 ) ) + vec3<f32>( 0.5 ) ) / object.nodeUniform6 ) ) * vec3<f32>( nodeVar14 ) ), vec3<f32>( 0 ), vec3<f32>( nodeVar14 - vec3<u32>( 1, 1, 1 ) ) ) ), u32( 0.0 ) );
				let nodeConst22 = vec3<f32>( ( nodeVar19.w - nodeVar20.w ), ( nodeVar21.w - nodeVar22.w ), ( nodeVar23.w - nodeVar24.w ) );

				if ( ( ( length( nodeConst22 ) > 0.5 ) && ( dot( nodeConst22, nodeVar4 ) > 0.0 ) ) ) {

					nodeVar25 = normalize( nodeConst22 );

				} else {

					nodeVar25 = nodeVar4;

				}

				let nodeConst23 = nodeVar25;
				let nodeConst24 = ( nodeConst14 + ( nodeVar2 * vec3<f32>( nodeVar3 ) ) );
				let nodeConst25 = ( nodeConst24 + ( nodeConst23 * vec3<f32>( 0.03515625 ) ) );
				let nodeConst26 = max( dot( nodeConst23, object.nodeUniform8 ), 0.0 );
				nodeVar26 = vec3<f32>( 0.0, 0.0, 0.0 );

				if ( ( object.nodeUniform9 > 0.5 ) ) {

					nodeVar28 = textureDimensions( nodeUniform10, u32( 0.0 ) );
					nodeVar27 = textureLoad( nodeUniform10, vec3<u32>( clamp( floor( tsl_coord_clampS_clampT_3d( ( ( nodeVar8 + vec3<f32>( 0.5 ) ) / object.nodeUniform6 ) ) * vec3<f32>( nodeVar28 ) ), vec3<f32>( 0 ), vec3<f32>( nodeVar28 - vec3<u32>( 1, 1, 1 ) ) ) ), u32( 0.0 ) );
					nodeVar26 = nodeVar27.xyz;
					

				}


				if ( ( nodeConst26 > 0.0 ) ) {

					nodeVar30 = 1.0;

					if ( ( object.nodeUniform12 > 0.5 ) ) {

						nodeVar31 = ( ( nodeConst25 - object.nodeUniform5 ) / vec3<f32>( 0.046875 ) );
						nodeVar32 = floor( nodeVar31 );

						if ( ( abs( object.nodeUniform8.x ) < 0.000001 ) ) {

							nodeVar33 = 0.000001;

						} else {

							nodeVar33 = object.nodeUniform8.x;

						}


						if ( ( abs( object.nodeUniform8.y ) < 0.000001 ) ) {

							nodeVar34 = 0.000001;

						} else {

							nodeVar34 = object.nodeUniform8.y;

						}


						if ( ( abs( object.nodeUniform8.z ) < 0.000001 ) ) {

							nodeVar35 = 0.000001;

						} else {

							nodeVar35 = object.nodeUniform8.z;

						}

						let nodeConst27 = vec3<f32>( nodeVar33, nodeVar34, nodeVar35 );
						let nodeConst28 = sign( nodeConst27 );
						let nodeConst29 = abs( ( vec3<f32>( 1.0 ) / nodeConst27 ) );
						nodeVar36 = ( ( ( nodeVar32 + max( nodeConst28, vec3<f32>( 0.0 ) ) ) - nodeVar31 ) / nodeConst27 );

						for ( var i : i32 = 0; i < 198; i ++ ) {


							if ( ( ( ( ( ( ( nodeVar32.x < 0.0 ) || ( nodeVar32.y < 0.0 ) ) || ( nodeVar32.z < 0.0 ) ) || ( nodeVar32.x >= object.nodeUniform6.x ) ) || ( nodeVar32.y >= object.nodeUniform6.y ) ) || ( nodeVar32.z >= object.nodeUniform6.z ) ) ) {

								break;
								

							}

							nodeVar37 = textureLoad( nodeUniform7, vec3<u32>( clamp( floor( tsl_coord_clampS_clampT_3d( ( ( nodeVar32 + vec3<f32>( 0.5 ) ) / object.nodeUniform6 ) ) * vec3<f32>( nodeVar14 ) ), vec3<f32>( 0 ), vec3<f32>( nodeVar14 - vec3<u32>( 1, 1, 1 ) ) ) ), u32( 0.0 ) );
							let nodeConst30 = nodeVar37;

							if ( ( nodeConst30.w > 0.5 ) ) {

								nodeVar30 = 0.0;
								break;
								

							}

							let nodeConst31 = ( ( nodeVar36.x < nodeVar36.y ) && ( nodeVar36.x < nodeVar36.z ) );

							if ( nodeConst31 ) {

								nodeVar38 = 1.0;

							} else {

								nodeVar38 = 0.0;

							}

							let nodeConst32 = ( ( ! nodeConst31 ) && ( nodeVar36.y < nodeVar36.z ) );

							if ( nodeConst32 ) {

								nodeVar39 = 1.0;

							} else {

								nodeVar39 = 0.0;

							}


							if ( ( nodeConst31 || nodeConst32 ) ) {

								nodeVar40 = 0.0;

							} else {

								nodeVar40 = 1.0;

							}

							let nodeConst33 = vec3<f32>( nodeVar38, nodeVar39, nodeVar40 );
							nodeVar32 = ( nodeVar32 + ( nodeConst28 * nodeConst33 ) );
							nodeVar36 = ( nodeVar36 + ( nodeConst29 * nodeConst33 ) );

						}

						

					}

					nodeVar29 = nodeVar30;

				} else {

					nodeVar29 = 0.0;

				}


				if ( ( object.nodeUniform13 > 0.5 ) ) {

					let nodeConst34 = ( vec3<f32>( 0.5, 0.5, 0.5 ) / object.nodeUniform14 );
					let nodeConst35 = clamp( ( ( ( nodeConst24 + ( ( ( nodeConst23 * object.nodeUniform4 ) * vec3<f32>( 0.5 ) ) * step( vec3<f32>( 1.5 ), object.nodeUniform14 ) ) ) - object.nodeUniform3 ) / ( object.nodeUniform15 - object.nodeUniform3 ) ), nodeConst34, ( vec3<f32>( 1.0 ) - nodeConst34 ) );
					let nodeConst36 = ( ( nodeConst35.z * object.nodeUniform14.z ) + 1.0 );
					let nodeConst37 = ( object.nodeUniform14.z + 2.0 );
					let nodeConst38 = ( nodeConst37 * 7.0 );
					nodeVar42 = textureSampleLevel( nodeUniform16, nodeUniform16_sampler, vec3<f32>( nodeConst35.xy, ( ( nodeConst36 + ( nodeConst37 * 0.0 ) ) / nodeConst38 ) ), 0.0 );
					nodeVar43 = textureSampleLevel( nodeUniform16, nodeUniform16_sampler, vec3<f32>( nodeConst35.xy, ( ( nodeConst36 + ( nodeConst37 * 1.0 ) ) / nodeConst38 ) ), 0.0 );
					nodeVar44 = textureSampleLevel( nodeUniform16, nodeUniform16_sampler, vec3<f32>( nodeConst35.xy, ( ( nodeConst36 + ( nodeConst37 * 2.0 ) ) / nodeConst38 ) ), 0.0 );
					nodeVar45 = textureSampleLevel( nodeUniform16, nodeUniform16_sampler, vec3<f32>( nodeConst35.xy, ( ( nodeConst36 + ( nodeConst37 * 3.0 ) ) / nodeConst38 ) ), 0.0 );
					nodeVar46 = textureSampleLevel( nodeUniform16, nodeUniform16_sampler, vec3<f32>( nodeConst35.xy, ( ( nodeConst36 + ( nodeConst37 * 4.0 ) ) / nodeConst38 ) ), 0.0 );
					nodeVar47 = textureSampleLevel( nodeUniform16, nodeUniform16_sampler, vec3<f32>( nodeConst35.xy, ( ( nodeConst36 + ( nodeConst37 * 5.0 ) ) / nodeConst38 ) ), 0.0 );
					nodeVar48 = textureSampleLevel( nodeUniform16, nodeUniform16_sampler, vec3<f32>( nodeConst35.xy, ( ( nodeConst36 + ( nodeConst37 * 6.0 ) ) / nodeConst38 ) ), 0.0 );
					let nodeConst39 = array< vec3<f32>, 9 >( nodeVar42.xyz, vec3<f32>( nodeVar42.w, nodeVar43.xy ), vec3<f32>( nodeVar43.zw, nodeVar44.x ), nodeVar44.yzw, nodeVar45.xyz, vec3<f32>( nodeVar45.w, nodeVar46.xy ), vec3<f32>( nodeVar46.zw, nodeVar47.x ), nodeVar47.yzw, nodeVar48.xyz );
					nodeVar41 = max( ( ( ( ( ( ( ( ( ( nodeConst39[ 0u ] * vec3<f32>( 0.886227 ) ) + ( ( nodeConst39[ 1u ] * vec3<f32>( 1.023328 ) ) * vec3<f32>( nodeConst23.y ) ) ) + ( ( nodeConst39[ 2u ] * vec3<f32>( 1.023328 ) ) * vec3<f32>( nodeConst23.z ) ) ) + ( ( nodeConst39[ 3u ] * vec3<f32>( 1.023328 ) ) * vec3<f32>( nodeConst23.x ) ) ) + ( ( ( nodeConst39[ 4u ] * vec3<f32>( 0.858086 ) ) * vec3<f32>( nodeConst23.x ) ) * vec3<f32>( nodeConst23.y ) ) ) + ( ( ( nodeConst39[ 5u ] * vec3<f32>( 0.858086 ) ) * vec3<f32>( nodeConst23.y ) ) * vec3<f32>( nodeConst23.z ) ) ) + ( nodeConst39[ 6u ] * vec3<f32>( ( ( ( nodeConst23.z * nodeConst23.z ) * 0.743125 ) - 0.247708 ) ) ) ) + ( ( ( nodeConst39[ 7u ] * vec3<f32>( 0.858086 ) ) * vec3<f32>( nodeConst23.x ) ) * vec3<f32>( nodeConst23.z ) ) ) + ( ( nodeConst39[ 8u ] * vec3<f32>( 0.429043 ) ) * vec3<f32>( ( ( nodeConst23.x * nodeConst23.x ) - ( nodeConst23.y * nodeConst23.y ) ) ) ) ), vec3<f32>( 0.0, 0.0, 0.0 ) );

				} else {

					nodeVar41 = vec3<f32>( 0.0, 0.0, 0.0 );

				}

				nodeVar18 = ( nodeVar26 + ( ( ( nodeVar6 * nodeVar6 ) * vec3<f32>( 0.3183098861837907 ) ) * ( ( ( object.nodeUniform11 * vec3<f32>( nodeConst26 ) ) * vec3<f32>( nodeVar29 ) ) + nodeVar41 ) ) );
				

			} else {

				nodeVar49 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, vec3<f32>( ( - nodeVar2.x ), nodeVar2.yz ), 0.0 );
				nodeVar18 = ( nodeVar49.xyz * vec3<f32>( object.nodeUniform18 ) );
				

			}

			nodeVar0 = nodeVar18;
			

		}

		

	}


	// result

	output.color = vec4<f32>( nodeVar0, 1.0 );

	return output;

}
