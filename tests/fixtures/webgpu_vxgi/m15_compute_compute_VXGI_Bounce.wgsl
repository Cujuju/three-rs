// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 4 ) @group( 0 ) var nodeUniform6_sampler : sampler;
@binding( 5 ) @group( 0 ) var nodeUniform6 : texture_3d<f32>;
@binding( 6 ) @group( 0 ) var nodeUniform11_sampler : sampler;
@binding( 7 ) @group( 0 ) var nodeUniform11 : texture_3d<f32>;
@binding( 8 ) @group( 0 ) var nodeUniform13_sampler : sampler;
@binding( 9 ) @group( 0 ) var nodeUniform13 : texture_3d<f32>;
@binding( 10 ) @group( 0 ) var nodeUniform14 : texture_storage_3d<rgba16float, write>;

struct nodeUniform1Struct {
	value : array< u32 >
};
@binding( 1 ) @group( 0 )
var<storage, read> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform2Struct {
	value : array< u32 >
};
@binding( 2 ) @group( 0 )
var<storage, read> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform3Struct {
	value : array< vec4<f32> >
};
@binding( 3 ) @group( 0 )
var<storage, read> nodeUniform3 : nodeUniform3Struct;

struct objectStruct {
	nodeUniform0 : u32,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform12 : f32,
	nodeUniform15 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec4<f32>;

// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}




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


	// flow -> VXGI / Bounce
	if ( instanceIndex >= object.nodeUniform15 ) { return; }


	if ( ( instanceIndex < object.nodeUniform0 ) ) {

		let nodeConst0 = vec3<u32>( ( instanceIndex % 72u ), ( ( instanceIndex / 72u ) % 56u ), ( instanceIndex / 4032u ) );
		let nodeConst1 = nodeUniform1.value[ instanceIndex ];
		nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

		if ( ( nodeConst1 != 0u ) ) {

			let nodeConst2 = ( ( ( nodeUniform2.value[ instanceIndex ] & 67108863u ) - 1u ) * 5u );
			let nodeConst3 = nodeUniform3.value[ nodeConst2 ].xyz;
			let nodeConst4 = nodeUniform3.value[ ( nodeConst2 + 1u ) ].xyz;
			let nodeConst5 = nodeUniform3.value[ ( nodeConst2 + 2u ) ].xyz;
			let nodeConst6 = nodeUniform3.value[ ( nodeConst2 + 3u ) ];
			nodeVar1 = normalize( cross( ( nodeConst4 - nodeConst3 ), ( nodeConst5 - nodeConst3 ) ) );

			if ( ( nodeConst6.w == 1.0 ) ) {

				nodeVar2 = ( - nodeVar1 );

			} else {

				nodeVar2 = nodeVar1;

			}

			nodeVar1 = nodeVar2;
			let nodeConst7 = ( object.nodeUniform4 + ( ( vec3<f32>( nodeConst0 ) + vec3<f32>( 0.5 ) ) * vec3<f32>( object.nodeUniform5 ) ) );
			nodeVar3 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, ( ( vec3<f32>( nodeConst0 ) + vec3<f32>( 0.5 ) ) / vec3<f32>( 72.0, 56.0, 72.0 ) ), 0.0 );
			let nodeConst8 = nodeVar3;
			let nodeConst9 = fn5( instanceIndex );
			let nodeConst10 = ( nodeConst7 + ( nodeVar1 * vec3<f32>( ( object.nodeUniform5 * 1.5 ) ) ) );

			if ( ( abs( nodeVar1.y ) < 0.99 ) ) {

				nodeVar4 = vec3<f32>( 0.0, 1.0, 0.0 );

			} else {

				nodeVar4 = vec3<f32>( 1.0, 0.0, 0.0 );

			}

			let nodeConst11 = normalize( cross( nodeVar1, nodeVar4 ) );
			let nodeConst12 = cross( nodeVar1, nodeConst11 );
			nodeVar5 = vec3<f32>( 0.0, 0.0, 0.0 );

			for ( var c : u32 = 0u; c < 8u; c ++ ) {

				let nodeConst13 = ( ( f32( c ) + 0.5 ) / 8.0 );
				let nodeConst14 = fract( ( ( f32( ( ( 2654435769u * c ) >> 8u ) ) * 5.960464477539063e-8 ) + nodeConst9 ) );
				let nodeConst15 = sqrt( nodeConst13 );
				let nodeConst16 = sqrt( ( 1.0 - nodeConst13 ) );
				let nodeConst17 = ( nodeConst14 * ( 3.141592653589793 * 2.0 ) );
				let nodeConst18 = normalize( ( ( ( nodeConst11 * vec3<f32>( ( cos( nodeConst17 ) * nodeConst15 ) ) ) + ( nodeConst12 * vec3<f32>( ( sin( nodeConst17 ) * nodeConst15 ) ) ) ) + ( nodeVar1 * vec3<f32>( nodeConst16 ) ) ) );
				nodeVar6 = vec3<f32>( 0.0, 0.0, 0.0 );
				nodeVar7 = 0.0;
				let nodeConst19 = ( object.nodeUniform4 + object.nodeUniform7 );

				if ( ( abs( nodeConst18.x ) < 0.000001 ) ) {

					nodeVar8 = 0.000001;

				} else {

					nodeVar8 = nodeConst18.x;

				}


				if ( ( abs( nodeConst18.y ) < 0.000001 ) ) {

					nodeVar9 = 0.000001;

				} else {

					nodeVar9 = nodeConst18.y;

				}


				if ( ( abs( nodeConst18.z ) < 0.000001 ) ) {

					nodeVar10 = 0.000001;

				} else {

					nodeVar10 = nodeConst18.z;

				}

				let nodeConst20 = vec3<f32>( nodeVar8, nodeVar9, nodeVar10 );
				let nodeConst21 = ( vec3<f32>( 1.0 ) / nodeConst20 );
				let nodeConst22 = ( ( object.nodeUniform4 - nodeConst10 ) * nodeConst21 );
				let nodeConst23 = ( ( nodeConst19 - nodeConst10 ) * nodeConst21 );
				let nodeConst24 = min( nodeConst22, nodeConst23 );
				let nodeConst25 = max( nodeConst22, nodeConst23 );
				let nodeConst26 = max( max( nodeConst24.x, nodeConst24.y ), max( nodeConst24.z, 0.0 ) );
				let nodeConst27 = min( min( nodeConst25.x, nodeConst25.y ), nodeConst25.z );
				nodeVar11 = max( nodeConst26, object.nodeUniform5 );

				if ( ( object.nodeUniform8 > 0.0 ) ) {

					nodeVar12 = object.nodeUniform8;

				} else {

					nodeVar12 = 10000000000.0;

				}

				let nodeConst28 = min( nodeConst27, nodeVar12 );
				let nodeConst29 = ( nodeConst18 * nodeConst18 );

				if ( ( nodeConst27 > nodeVar11 ) ) {


					for ( var s : i32 = 0; s < 128; s ++ ) {


						if ( ( ( nodeVar11 >= nodeConst28 ) || ( nodeVar7 >= 0.98 ) ) ) {

							break;
							

						}

						let nodeConst30 = max( ( ( nodeVar11 * 2.0 ) * tan( radians( ( object.nodeUniform9 * 0.5 ) ) ) ), object.nodeUniform5 );
						let nodeConst31 = clamp( log2( ( nodeConst30 / object.nodeUniform5 ) ), 0.0, object.nodeUniform10 );
						let nodeConst32 = ( nodeConst10 + ( nodeConst18 * vec3<f32>( nodeVar11 ) ) );
						let nodeConst33 = ( ( nodeConst32 - object.nodeUniform4 ) / object.nodeUniform7 );
						nodeVar13 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, nodeConst33, nodeConst31 );
						let nodeConst34 = nodeVar13;
						let nodeConst35 = ( 1.0 - pow( ( 1.0 - clamp( dot( nodeConst34.xyz, nodeConst29 ), 0.0, 1.0 ) ), object.nodeUniform12 ) );
						let nodeConst36 = ( nodeConst35 * ( 1.0 - nodeVar7 ) );
						nodeVar14 = textureSampleLevel( nodeUniform13, nodeUniform13_sampler, nodeConst33, nodeConst31 );
						let nodeConst37 = nodeVar14;
						nodeVar6 = ( nodeVar6 + ( ( nodeConst37.xyz / vec3<f32>( max( nodeConst37.w, 0.0001 ) ) ) * vec3<f32>( nodeConst36 ) ) );
						nodeVar7 = ( nodeVar7 + nodeConst36 );
						nodeVar11 = ( nodeVar11 + ( ( object.nodeUniform5 * exp2( nodeConst31 ) ) * object.nodeUniform12 ) );

					}

					

				}

				nodeVar5 = ( nodeVar5 + nodeVar6 );

			}

			nodeVar0 = vec4<f32>( ( nodeConst8.xyz + ( ( nodeConst6.xyz * ( nodeVar5 / vec3<f32>( 8.0 ) ) ) * vec3<f32>( nodeConst8.w ) ) ), nodeConst8.w );
			

		}

		textureStore( nodeUniform14, nodeConst0, nodeVar0 );
		

	}


	

}
