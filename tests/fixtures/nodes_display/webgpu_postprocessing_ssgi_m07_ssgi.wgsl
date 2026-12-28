// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputType {
	@location( 0 ) m0 : f32,
	@location( 1 ) m1 : vec3<f32>,
	
};
var<private> output : OutputType;

// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform1_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform1 : texture_depth_2d;
@binding( 3 ) @group( 0 ) var nodeUniform5_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform5 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform20_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform20 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform6 : u32,
	nodeUniform7 : u32,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : u32,
	nodeUniform12 : vec2<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform19 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec2<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : vec2<u32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : bool;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : bool;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : u32;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : f32;
var<private> nodeVar33 : vec2<f32>;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : vec2<f32>;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : u32;
var<private> nodeVar41 : vec4<f32>;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : f32;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn143 ( position : vec2<f32> ) -> f32 {

	


	return ( 0.25 * f32( ( i32( ( position.y - position.x ) ) & 3 ) ) );

}


fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
fn fn0 ( uv : vec2<f32> ) -> f32 {

	


	return fract( ( sin( tsl_mod_float( dot( uv, vec2<f32>( 12.9898, 78.233 ) ), 3.141592653589793 ) ) * 43758.5453 ) );

}


fn fn144 ( value : vec2<f32> ) -> vec2<f32> {

	var nodeVar1 : f32;
	var nodeVar2 : f32;

	var nodeVar0 : vec2<f32> = ( ( abs( value ) * vec2<f32>( -0.156583 ) ) + vec2<f32>( 1.5707963267948966 ) );
	nodeVar0 = ( nodeVar0 * sqrt( ( vec2<f32>( 1.0 ) - abs( value ) ) ) );

	if ( ( value.x >= 0.0 ) ) {

		nodeVar1 = nodeVar0.x;

	} else {

		nodeVar1 = ( 3.141592653589793 - nodeVar0.x );

	}


	if ( ( value.y >= 0.0 ) ) {

		nodeVar2 = nodeVar0.y;

	} else {

		nodeVar2 = ( 3.141592653589793 - nodeVar0.y );

	}


	return vec2<f32>( nodeVar1, nodeVar2 );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	nodeVar0 = 0.0;
	nodeVar1 = nodeVarying0;

	if ( ( object.nodeUniform0 < 1.0 ) ) {

		nodeVar2 = vec4<f32>( textureGather( nodeUniform1, nodeUniform1_sampler, nodeVarying0) );
		let nodeConst0 = nodeVar2;
		let nodeConst1 = min( min( nodeConst0.x, nodeConst0.y ), min( nodeConst0.z, nodeConst0.w ) );
		let nodeConst2 = max( max( nodeConst0.x, nodeConst0.y ), max( nodeConst0.z, nodeConst0.w ) );
		nodeVar0 = nodeConst1;
		let nodeConst3 = ( ( object.nodeUniform2 * object.nodeUniform3 ) / ( ( ( object.nodeUniform3 - object.nodeUniform2 ) * nodeConst1 ) - object.nodeUniform3 ) );
		let nodeConst4 = ( ( object.nodeUniform2 * object.nodeUniform3 ) / ( ( ( object.nodeUniform3 - object.nodeUniform2 ) * nodeConst2 ) - object.nodeUniform3 ) );

		if ( ( abs( ( ( nodeConst3 / nodeConst4 ) - 1.0 ) ) > 0.01 ) ) {

			let nodeConst5 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );

			if ( ( nodeConst0.w == nodeConst1 ) ) {

				nodeVar3 = vec2<f32>( 0.5, 0.5 );

			} else {


				if ( ( nodeConst0.z == nodeConst1 ) ) {

					nodeVar4 = vec2<f32>( 1.5, 0.5 );

				} else {


					if ( ( nodeConst0.y == nodeConst1 ) ) {

						nodeVar5 = vec2<f32>( 1.5, 1.5 );

					} else {

						nodeVar5 = vec2<f32>( 0.5, 1.5 );

					}

					nodeVar4 = nodeVar5;

				}

				nodeVar3 = nodeVar4;

			}

			let nodeConst6 = nodeVar3;
			nodeVar1 = ( ( floor( ( ( nodeVarying0 * nodeConst5 ) - vec2<f32>( 0.5 ) ) ) + nodeConst6 ) / nodeConst5 );
			

		}

		

	} else {

		nodeVar7 = textureDimensions( nodeUniform1, u32( 0 ) );
		nodeVar6 = textureLoad( nodeUniform1, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar7 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar7 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		nodeVar0 = nodeVar6;
		

	}


	if ( ( nodeVar0 >= 1.0 ) ) {

		discard;
		

	}

	let nodeConst7 = ( object.nodeUniform4 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVarying0.x, ( 1.0 - nodeVarying0.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar0 ), 1.0 ) );
	var nodeVar8 : vec3<f32> = ( nodeConst7.xyz / vec3<f32>( nodeConst7.w ) );
	nodeVar9 = nodeVar8;
	nodeVar10 = textureSample( nodeUniform5, nodeUniform5_sampler, nodeVar1 );
	nodeVar11 = normalize( ( ( nodeVar10 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) ).xyz );
	nodeVar12 = normalize( ( - nodeVar9 ) );
	var nodeVar13 : f32 = 0.0;
	var nodeVar14 : vec3<f32> = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst8 = object.nodeUniform6;
	let nodeConst9 = object.nodeUniform7;
	let nodeConst10 = object.nodeUniform8;
	let nodeConst11 = object.nodeUniform9;
	let nodeConst12 = object.nodeUniform10;
	nodeVar15 = 0.0;
	nodeVar16 = bool( object.nodeUniform11 );

	if ( nodeVar16 ) {

		nodeVar15 = ( ( nodeConst12 * ( object.nodeUniform12.x / 2.0 ) ) / 16.0 );
		

	} else {

		nodeVar15 = max( ( ( nodeConst12 * object.nodeUniform13 ) / ( - nodeVar9.z ) ), f32( nodeConst9 ) );
		

	}

	nodeVar15 = ( nodeVar15 / ( f32( nodeConst9 ) + 1.0 ) );
	let nodeConst13 = ( max( 1.0, f32( ( nodeConst9 - 1u ) ) ) * nodeVar15 );
	var nodeVar17 : u32 = 0u;

	for ( var i : u32 = 0u; i < nodeConst8; i ++ ) {

		let nodeConst14 = ( ( ( f32( i ) + fn33( fragCoord.xy ) ) + object.nodeUniform14 ) * ( 3.141592653589793 / f32( nodeConst8 ) ) );
		let nodeConst15 = vec3<f32>( vec2<f32>( cos( nodeConst14 ), sin( nodeConst14 ) ), 0.0 );
		let nodeConst16 = ( nodeConst15.xy * ( vec2<f32>( 1.0 ) / object.nodeUniform12 ) );
		let nodeConst17 = normalize( cross( nodeConst15, nodeVar12 ) );
		let nodeConst18 = cross( nodeVar12, nodeConst17 );
		let nodeConst19 = ( nodeVar11 - ( nodeConst17 * vec3<f32>( dot( nodeVar11, nodeConst17 ) ) ) );
		let nodeConst20 = normalize( nodeConst19 );
		let nodeConst21 = clamp( dot( nodeConst20, nodeVar12 ), -1.0, 1.0 );
		let nodeConst22 = ( ( - sign( dot( nodeConst19, nodeConst18 ) ) ) * acos( nodeConst21 ) );
		nodeVar17 = 0u;
		let nodeConst23 = object.nodeUniform7;
		let nodeConst24 = object.nodeUniform15;
		let nodeConst25 = object.nodeUniform16;
		let nodeConst26 = object.nodeUniform17;
		var nodeVar18 : vec3<f32> = vec3<f32>( 0.0, 0.0, 0.0 );

		for ( var i : u32 = 0u; i < nodeConst23; i ++ ) {

			let nodeConst27 = ( fract( ( fn143( fragCoord.xy ) + object.nodeUniform18 ) ) + ( ( fn0( ( nodeVarying0 + vec2<f32>( ( object.nodeUniform14 * 0.02 ) ) ) ) * 2.0 ) - 1.0 ) );
			let nodeConst28 = ( pow( abs( ( ( nodeVar15 * ( f32( i ) + nodeConst27 ) ) / nodeConst13 ) ), nodeConst24 ) * nodeConst13 );
			let nodeConst29 = ( nodeConst16 * vec2<f32>( max( nodeConst28, ( f32( i ) + 1.0 ) ) ) );

			if ( true ) {

				nodeVar19 = vec2<f32>( 1.0, -1.0 );

			} else {

				nodeVar19 = vec2<f32>( -1.0, 1.0 );

			}

			let nodeConst30 = ( nodeVarying0 + ( nodeConst29 * nodeVar19 ) );

			if ( ( ( ( ( nodeConst30.x <= 0.0 ) || ( nodeConst30.y <= 0.0 ) ) || ( nodeConst30.x >= 1.0 ) ) || ( nodeConst30.y >= 1.0 ) ) ) {

				break;
				

			}

			nodeVar7 = textureDimensions( nodeUniform1, u32( 0 ) );
			nodeVar20 = textureLoad( nodeUniform1, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst30 ) * vec2<f32>( nodeVar7 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar7 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst31 = ( object.nodeUniform4 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst30.x, ( 1.0 - nodeConst30.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar20 ), 1.0 ) );
			let nodeConst32 = ( nodeConst31.xyz / vec3<f32>( nodeConst31.w ) );
			let nodeConst33 = normalize( ( nodeConst32 - nodeVar9 ) );

			if ( true ) {


				if ( true ) {

					nodeVar22 = 1.0;

				} else {

					nodeVar22 = -1.0;

				}

				nodeVar24 = bool( object.nodeUniform19 );

				if ( nodeVar24 ) {

					nodeVar23 = ( clamp( ( ( - nodeConst32.z ) / object.nodeUniform3 ), 0.0, 1.0 ) * 100.0 );

				} else {

					nodeVar23 = 1.0;

				}

				let nodeConst34 = clamp( ( ( ( vec2<f32>( nodeVar22 ) * ( - fn144( clamp( vec2<f32>( dot( nodeConst33, nodeVar12 ), dot( normalize( ( ( nodeConst32 - ( ( vec3<f32>( nodeVar23 ) * nodeVar12 ) * vec3<f32>( nodeConst25 ) ) ) - nodeVar9 ) ), nodeVar12 ) ), vec2<f32>( -1.0 ), vec2<f32>( 1.0 ) ) ) ) ) - vec2<f32>( ( nodeConst22 - 1.5707963267948966 ) ) ) / vec2<f32>( 3.141592653589793 ) ), vec2<f32>( 0.0 ), vec2<f32>( 1.0 ) );
				nodeVar21 = nodeConst34.yx;

			} else {


				if ( true ) {

					nodeVar25 = 1.0;

				} else {

					nodeVar25 = -1.0;

				}

				nodeVar24 = bool( object.nodeUniform19 );

				if ( nodeVar24 ) {

					nodeVar26 = ( clamp( ( ( - nodeConst32.z ) / object.nodeUniform3 ), 0.0, 1.0 ) * 100.0 );

				} else {

					nodeVar26 = 1.0;

				}

				let nodeConst34 = clamp( ( ( ( vec2<f32>( nodeVar25 ) * ( - fn144( clamp( vec2<f32>( dot( nodeConst33, nodeVar12 ), dot( normalize( ( ( nodeConst32 - ( ( vec3<f32>( nodeVar26 ) * nodeVar12 ) * vec3<f32>( nodeConst25 ) ) ) - nodeVar9 ) ), nodeVar12 ) ), vec2<f32>( -1.0 ), vec2<f32>( 1.0 ) ) ) ) ) - vec2<f32>( ( nodeConst22 - 1.5707963267948966 ) ) ) / vec2<f32>( 3.141592653589793 ) ), vec2<f32>( 0.0 ), vec2<f32>( 1.0 ) );
				nodeVar21 = nodeConst34;

			}

			let nodeConst35 = nodeVar21.x;
			let nodeConst36 = nodeVar21.y;
			let nodeConst37 = u32( ( nodeVar21 * vec2<f32>( 32.0 ) ).x );
			let nodeConst38 = u32( ceil( ( ( nodeConst36 - nodeConst35 ) * 32.0 ) ) );

			if ( ( nodeConst38 > 0u ) ) {

				nodeVar27 = ( 4294967295u >> ( ( 32u - 32u ) + ( 32u - nodeConst38 ) ) );

			} else {

				nodeVar27 = 0u;

			}

			let nodeConst39 = nodeVar27;
			let nodeConst40 = ( ( nodeConst39 << nodeConst37 ) & ( ~ nodeVar17 ) );
			nodeVar17 = ( nodeVar17 | nodeConst40 );
			let nodeConst41 = countOneBits( nodeConst40 );

			if ( ( nodeConst41 > 0u ) ) {

				nodeVar28 = textureSample( nodeUniform20, nodeUniform20_sampler, nodeConst30 );

				if ( ( dot( nodeVar28.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) > 0.001 ) ) {

					let nodeConst42 = normalize( nodeConst33 );
					let nodeConst43 = clamp( dot( nodeVar11, nodeConst42 ), 0.0, 1.0 );

					if ( ( nodeConst43 > 0.001 ) ) {

						nodeVar30 = textureSample( nodeUniform5, nodeUniform5_sampler, nodeConst30 );
						let nodeConst44 = normalize( ( ( nodeVar30 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) ).xyz );

						if ( ( ( nodeConst26 > 0.0 ) && ( dot( nodeConst44, nodeVar12 ) > 0.0 ) ) ) {

							let nodeConst45 = dot( nodeConst44, ( - nodeConst42 ) );

							if ( ( sign( nodeConst45 ) < 0.0 ) ) {

								nodeVar31 = ( abs( nodeConst45 ) * nodeConst26 );

							} else {

								nodeVar31 = abs( nodeConst45 );

							}

							nodeVar29 = nodeVar31;

						} else {

							let nodeConst45 = dot( nodeConst44, ( - nodeConst42 ) );
							nodeVar29 = clamp( nodeConst45, 0.0, 1.0 );

						}

						nodeVar18 = ( nodeVar18 + ( ( ( vec3<f32>( ( f32( nodeConst41 ) / 32.0 ) ) * nodeVar28.xyz ) * vec3<f32>( nodeConst43 ) ) * vec3<f32>( nodeVar29 ) ) );
						

					}

					

				}

				

			}


		}

		nodeVar14 = ( nodeVar14 + nodeVar18 );
		let nodeConst46 = object.nodeUniform7;
		let nodeConst47 = object.nodeUniform15;
		let nodeConst48 = object.nodeUniform16;
		let nodeConst49 = object.nodeUniform17;
		var nodeVar32 : vec3<f32> = vec3<f32>( 0.0, 0.0, 0.0 );

		for ( var i : u32 = 0u; i < nodeConst46; i ++ ) {

			let nodeConst27 = ( fract( ( fn143( fragCoord.xy ) + object.nodeUniform18 ) ) + ( ( fn0( ( nodeVarying0 + vec2<f32>( ( object.nodeUniform14 * 0.02 ) ) ) ) * 2.0 ) - 1.0 ) );
			let nodeConst50 = ( pow( abs( ( ( nodeVar15 * ( f32( i ) + nodeConst27 ) ) / nodeConst13 ) ), nodeConst47 ) * nodeConst13 );
			let nodeConst51 = ( nodeConst16 * vec2<f32>( max( nodeConst50, ( f32( i ) + 1.0 ) ) ) );

			if ( false ) {

				nodeVar33 = vec2<f32>( 1.0, -1.0 );

			} else {

				nodeVar33 = vec2<f32>( -1.0, 1.0 );

			}

			let nodeConst52 = ( nodeVarying0 + ( nodeConst51 * nodeVar33 ) );

			if ( ( ( ( ( nodeConst52.x <= 0.0 ) || ( nodeConst52.y <= 0.0 ) ) || ( nodeConst52.x >= 1.0 ) ) || ( nodeConst52.y >= 1.0 ) ) ) {

				break;
				

			}

			nodeVar7 = textureDimensions( nodeUniform1, u32( 0 ) );
			nodeVar34 = textureLoad( nodeUniform1, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst52 ) * vec2<f32>( nodeVar7 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar7 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst53 = ( object.nodeUniform4 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst52.x, ( 1.0 - nodeConst52.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar34 ), 1.0 ) );
			let nodeConst54 = ( nodeConst53.xyz / vec3<f32>( nodeConst53.w ) );
			let nodeConst55 = normalize( ( nodeConst54 - nodeVar9 ) );

			if ( false ) {


				if ( false ) {

					nodeVar36 = 1.0;

				} else {

					nodeVar36 = -1.0;

				}

				nodeVar24 = bool( object.nodeUniform19 );

				if ( nodeVar24 ) {

					nodeVar37 = ( clamp( ( ( - nodeConst54.z ) / object.nodeUniform3 ), 0.0, 1.0 ) * 100.0 );

				} else {

					nodeVar37 = 1.0;

				}

				let nodeConst56 = clamp( ( ( ( vec2<f32>( nodeVar36 ) * ( - fn144( clamp( vec2<f32>( dot( nodeConst55, nodeVar12 ), dot( normalize( ( ( nodeConst54 - ( ( vec3<f32>( nodeVar37 ) * nodeVar12 ) * vec3<f32>( nodeConst48 ) ) ) - nodeVar9 ) ), nodeVar12 ) ), vec2<f32>( -1.0 ), vec2<f32>( 1.0 ) ) ) ) ) - vec2<f32>( ( nodeConst22 - 1.5707963267948966 ) ) ) / vec2<f32>( 3.141592653589793 ) ), vec2<f32>( 0.0 ), vec2<f32>( 1.0 ) );
				nodeVar35 = nodeConst56.yx;

			} else {


				if ( false ) {

					nodeVar38 = 1.0;

				} else {

					nodeVar38 = -1.0;

				}

				nodeVar24 = bool( object.nodeUniform19 );

				if ( nodeVar24 ) {

					nodeVar39 = ( clamp( ( ( - nodeConst54.z ) / object.nodeUniform3 ), 0.0, 1.0 ) * 100.0 );

				} else {

					nodeVar39 = 1.0;

				}

				let nodeConst56 = clamp( ( ( ( vec2<f32>( nodeVar38 ) * ( - fn144( clamp( vec2<f32>( dot( nodeConst55, nodeVar12 ), dot( normalize( ( ( nodeConst54 - ( ( vec3<f32>( nodeVar39 ) * nodeVar12 ) * vec3<f32>( nodeConst48 ) ) ) - nodeVar9 ) ), nodeVar12 ) ), vec2<f32>( -1.0 ), vec2<f32>( 1.0 ) ) ) ) ) - vec2<f32>( ( nodeConst22 - 1.5707963267948966 ) ) ) / vec2<f32>( 3.141592653589793 ) ), vec2<f32>( 0.0 ), vec2<f32>( 1.0 ) );
				nodeVar35 = nodeConst56;

			}

			let nodeConst57 = nodeVar35.x;
			let nodeConst58 = nodeVar35.y;
			let nodeConst59 = u32( ( nodeVar35 * vec2<f32>( 32.0 ) ).x );
			let nodeConst60 = u32( ceil( ( ( nodeConst58 - nodeConst57 ) * 32.0 ) ) );

			if ( ( nodeConst60 > 0u ) ) {

				nodeVar40 = ( 4294967295u >> ( ( 32u - 32u ) + ( 32u - nodeConst60 ) ) );

			} else {

				nodeVar40 = 0u;

			}

			let nodeConst61 = nodeVar40;
			let nodeConst62 = ( ( nodeConst61 << nodeConst59 ) & ( ~ nodeVar17 ) );
			nodeVar17 = ( nodeVar17 | nodeConst62 );
			let nodeConst63 = countOneBits( nodeConst62 );

			if ( ( nodeConst63 > 0u ) ) {

				nodeVar41 = textureSample( nodeUniform20, nodeUniform20_sampler, nodeConst52 );

				if ( ( dot( nodeVar41.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) > 0.001 ) ) {

					let nodeConst64 = normalize( nodeConst55 );
					let nodeConst65 = clamp( dot( nodeVar11, nodeConst64 ), 0.0, 1.0 );

					if ( ( nodeConst65 > 0.001 ) ) {

						nodeVar43 = textureSample( nodeUniform5, nodeUniform5_sampler, nodeConst52 );
						let nodeConst66 = normalize( ( ( nodeVar43 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) ).xyz );

						if ( ( ( nodeConst49 > 0.0 ) && ( dot( nodeConst66, nodeVar12 ) > 0.0 ) ) ) {

							let nodeConst67 = dot( nodeConst66, ( - nodeConst64 ) );

							if ( ( sign( nodeConst67 ) < 0.0 ) ) {

								nodeVar44 = ( abs( nodeConst67 ) * nodeConst49 );

							} else {

								nodeVar44 = abs( nodeConst67 );

							}

							nodeVar42 = nodeVar44;

						} else {

							let nodeConst67 = dot( nodeConst66, ( - nodeConst64 ) );
							nodeVar42 = clamp( nodeConst67, 0.0, 1.0 );

						}

						nodeVar32 = ( nodeVar32 + ( ( ( vec3<f32>( ( f32( nodeConst63 ) / 32.0 ) ) * nodeVar41.xyz ) * vec3<f32>( nodeConst65 ) ) * vec3<f32>( nodeVar42 ) ) );
						

					}

					

				}

				

			}


		}

		nodeVar14 = ( nodeVar14 + nodeVar32 );
		nodeVar13 = ( nodeVar13 + ( f32( countOneBits( nodeVar17 ) ) / 32.0 ) );

	}

	nodeVar13 = ( nodeVar13 / f32( nodeConst8 ) );
	nodeVar13 = clamp( pow( ( 1.0 - clamp( nodeVar13, 0.0, 1.0 ) ), nodeConst10 ), 0.0, 1.0 );
	nodeVar14 = ( nodeVar14 / vec3<f32>( f32( nodeConst8 ) ) );
	nodeVar14 = ( nodeVar14 * vec3<f32>( nodeConst11 ) );
	const nodeConst68 = 7.0;
	let nodeConst69 = dot( nodeVar14, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );

	if ( ( nodeConst69 > nodeConst68 ) ) {

		nodeVar45 = ( nodeConst68 / nodeConst69 );

	} else {

		nodeVar45 = 1.0;

	}

	nodeVar14 = ( nodeVar14 * vec3<f32>( nodeVar45 ) );
	let nodeConst70 = vec4<f32>( nodeVar14, nodeVar13 );
	output.m0 = nodeConst70.w;
	output.m1 = nodeConst70.xyz;

	// result

	return output;

}
