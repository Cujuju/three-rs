// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform1Struct {
	value : array< vec4<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform6Struct {
	value : array< atomic<u32> >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> nodeUniform6 : nodeUniform6Struct;

struct nodeUniform7Struct {
	value : array< atomic<u32> >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> nodeUniform7 : nodeUniform7Struct;

struct objectStruct {
	nodeUniform0 : u32,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : u32,
	nodeUniform5 : u32,
	nodeUniform8 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : vec3<i32>;
var<private> nodeVar11 : vec3<i32>;

// codes


@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32>,
	@builtin( subgroup_size ) subgroupSize : u32 ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> VXGI / Voxelize
	if ( instanceIndex >= object.nodeUniform8 ) { return; }


	if ( ( instanceIndex < object.nodeUniform0 ) ) {

		let nodeConst0 = ( instanceIndex * 5u );
		let nodeConst1 = ( 2.0 / object.nodeUniform3 );
		let nodeConst2 = ( ( nodeUniform1.value[ nodeConst0 ].xyz - object.nodeUniform2 ) * vec3<f32>( nodeConst1 ) );
		let nodeConst3 = ( ( nodeUniform1.value[ ( nodeConst0 + 1u ) ].xyz - object.nodeUniform2 ) * vec3<f32>( nodeConst1 ) );
		let nodeConst4 = ( ( nodeUniform1.value[ ( nodeConst0 + 2u ) ].xyz - object.nodeUniform2 ) * vec3<f32>( nodeConst1 ) );
		let nodeConst5 = cross( ( nodeConst3 - nodeConst2 ), ( nodeConst4 - nodeConst2 ) );
		let nodeConst6 = abs( nodeConst5 );
		let nodeConst7 = normalize( nodeConst5 );
		let nodeConst8 = ( ( nodeConst6.z >= nodeConst6.x ) && ( nodeConst6.z >= nodeConst6.y ) );
		let nodeConst9 = ( ( ! nodeConst8 ) && ( nodeConst6.y >= nodeConst6.x ) );

		if ( nodeConst8 ) {

			nodeVar0 = nodeConst2;

		} else {


			if ( nodeConst9 ) {

				nodeVar1 = nodeConst2.zxy;

			} else {

				nodeVar1 = nodeConst2.yzx;

			}

			nodeVar0 = nodeVar1;

		}

		let nodeConst10 = nodeVar0;

		if ( nodeConst8 ) {

			nodeVar2 = nodeConst3;

		} else {


			if ( nodeConst9 ) {

				nodeVar3 = nodeConst3.zxy;

			} else {

				nodeVar3 = nodeConst3.yzx;

			}

			nodeVar2 = nodeVar3;

		}

		let nodeConst11 = nodeVar2;

		if ( nodeConst8 ) {

			nodeVar4 = nodeConst4;

		} else {


			if ( nodeConst9 ) {

				nodeVar5 = nodeConst4.zxy;

			} else {

				nodeVar5 = nodeConst4.yzx;

			}

			nodeVar4 = nodeVar5;

		}

		let nodeConst12 = nodeVar4;

		if ( nodeConst8 ) {

			nodeVar6 = nodeConst5;

		} else {


			if ( nodeConst9 ) {

				nodeVar7 = nodeConst5.zxy;

			} else {

				nodeVar7 = nodeConst5.yzx;

			}

			nodeVar6 = nodeVar7;

		}

		let nodeConst13 = nodeVar6;

		if ( nodeConst8 ) {

			nodeVar8 = vec3<f32>( 144.0, 112.0, 144.0 );

		} else {


			if ( nodeConst9 ) {

				nodeVar9 = vec3<f32>( 144.0, 112.0, 144.0 ).zxy;

			} else {

				nodeVar9 = vec3<f32>( 144.0, 112.0, 144.0 ).yzx;

			}

			nodeVar8 = nodeVar9;

		}

		let nodeConst14 = nodeVar8;
		let nodeConst15 = min( nodeConst10, min( nodeConst11, nodeConst12 ) );
		let nodeConst16 = max( nodeConst10, max( nodeConst11, nodeConst12 ) );
		let nodeConst17 = max( i32( floor( nodeConst15.x ) ), 0 );
		let nodeConst18 = min( i32( floor( nodeConst16.x ) ), ( i32( nodeConst14.x ) - 1 ) );
		let nodeConst19 = max( i32( floor( nodeConst15.y ) ), 0 );
		let nodeConst20 = min( i32( floor( nodeConst16.y ) ), ( i32( nodeConst14.y ) - 1 ) );
		let nodeConst21 = sign( nodeConst13.z );
		let nodeConst22 = ( vec2<f32>( ( nodeConst10.xy.y - nodeConst11.xy.y ), ( nodeConst11.xy.x - nodeConst10.xy.x ) ) * vec2<f32>( nodeConst21 ) );
		let nodeConst23 = ( 0.5 * ( abs( nodeConst22.x ) + abs( nodeConst22.y ) ) );
		let nodeConst24 = ( vec2<f32>( ( nodeConst11.xy.y - nodeConst12.xy.y ), ( nodeConst12.xy.x - nodeConst11.xy.x ) ) * vec2<f32>( nodeConst21 ) );
		let nodeConst25 = ( 0.5 * ( abs( nodeConst24.x ) + abs( nodeConst24.y ) ) );
		let nodeConst26 = ( vec2<f32>( ( nodeConst12.xy.y - nodeConst10.xy.y ), ( nodeConst10.xy.x - nodeConst12.xy.x ) ) * vec2<f32>( nodeConst21 ) );
		let nodeConst27 = ( 0.5 * ( abs( nodeConst26.x ) + abs( nodeConst26.y ) ) );
		let nodeConst28 = ( ( 0.5 * ( abs( nodeConst13.x ) + abs( nodeConst13.y ) ) ) / abs( nodeConst13.z ) );

		for ( var i : i32 = nodeConst17; i <= nodeConst18; i ++ ) {

			for ( var j : i32 = nodeConst19; j <= nodeConst20; j ++ ) {

				let nodeConst29 = vec2<f32>( ( f32( i ) + 0.5 ), ( f32( j ) + 0.5 ) );

				if ( ( ( ( ( dot( nodeConst22, ( nodeConst29 - nodeConst10.xy ) ) + nodeConst23 ) >= 0.0 ) && ( ( dot( nodeConst24, ( nodeConst29 - nodeConst11.xy ) ) + nodeConst25 ) >= 0.0 ) ) && ( ( dot( nodeConst26, ( nodeConst29 - nodeConst12.xy ) ) + nodeConst27 ) >= 0.0 ) ) ) {

					let nodeConst30 = ( nodeConst10.z - ( ( ( nodeConst13.x * ( nodeConst29.x - nodeConst10.x ) ) + ( nodeConst13.y * ( nodeConst29.y - nodeConst10.y ) ) ) / nodeConst13.z ) );
					let nodeConst31 = max( i32( floor( max( ( nodeConst30 - nodeConst28 ), nodeConst15.z ) ) ), 0 );
					let nodeConst32 = min( i32( floor( min( ( nodeConst30 + nodeConst28 ), nodeConst16.z ) ) ), ( i32( nodeConst14.z ) - 1 ) );

					for ( var k : i32 = nodeConst31; k <= nodeConst32; k ++ ) {


						if ( nodeConst8 ) {

							nodeVar10 = vec3<i32>( i, j, k );

						} else {


							if ( nodeConst9 ) {

								nodeVar11 = vec3<i32>( j, k, i );

							} else {

								nodeVar11 = vec3<i32>( k, i, j );

							}

							nodeVar10 = nodeVar11;

						}

						let nodeConst33 = nodeVar10;
						let nodeConst34 = vec3<u32>( ( nodeConst33 / vec3<i32>( i32( 2.0 ) ) ) );
						let nodeConst35 = ( ( u32( ( nodeConst33.x & 1 ) ) | ( u32( ( nodeConst33.y & 1 ) ) << 1u ) ) | ( u32( ( nodeConst33.z & 1 ) ) << 2u ) );
						let nodeConst36 = ( nodeConst34.x + ( object.nodeUniform4 * ( nodeConst34.y + ( object.nodeUniform5 * nodeConst34.z ) ) ) );
						let nodeConst37 = abs( dot( nodeConst7, ( ( ( vec3<f32>( nodeConst34 ) * vec3<f32>( 2.0 ) ) + vec3<f32>( 1.0 ) ) - nodeConst2 ) ) );
						let nodeConst38 = u32( ( clamp( ( 1.0 - ( nodeConst37 / 1.7320508075688772 ) ), 0.0, 1.0 ) * 63.0 ) );
						atomicOr( &nodeUniform6.value[ nodeConst36 ], ( 1u << nodeConst35 ) );
						atomicMax( &nodeUniform7.value[ nodeConst36 ], ( ( nodeConst38 << 26u ) | ( instanceIndex + 1u ) ) );

					}

					

				}


			}

		}

		

	}


	

}
