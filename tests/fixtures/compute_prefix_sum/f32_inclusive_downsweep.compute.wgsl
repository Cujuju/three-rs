// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals
var<workgroup> WorkgroupArray_1703: array< f32, 16 >;

// structs


// uniforms

struct PrefixSumInputVecStruct {
	value : array< vec4<f32> >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> PrefixSumInputVec : PrefixSumInputVecStruct;

struct PrefixSumReductionStruct {
	value : array< f32 >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> PrefixSumReduction : PrefixSumReductionStruct;

struct PrefixSumOutputStruct {
	value : array< f32 >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> PrefixSumOutput : PrefixSumOutputStruct;

// vars


// codes


@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( subgroup_id ) subgroupIndex : u32,
	@builtin( subgroup_invocation_id ) invocationSubgroupIndex : u32,
	@builtin( local_invocation_index ) invocationLocalIndex : u32,
	@builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32>,
	@builtin( subgroup_size ) subgroupSize : u32 ) {

	// local vars
	
	var subgroupOffset : u32;
	var workgroupOffset : u32;
	var nodeVar0 : u32;
	var nodeVar1 : array< vec4<f32>, 4 >;
	var nodeVar2 : f32;
	var laneMask : u32;
	var clockwiseShift : u32;
	var prevAccGreatestValue : f32;
	var nodeVar3 : vec4<f32>;
	var nodeVar4 : u32;
	var nodeVar5 : u32;
	var subgroupSizeLog : u32;
	var spineSize : u32;
	var spineSizeLog : u32;
	var subgroupAlignedSize : u32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : vec4<f32>;
	var nodeVar12 : u32;
	var nodeVar13 : u32;
	var nodeVar14 : vec4<f32>;


	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Prefix Sum / Downsweep
	subgroupOffset = ( ( subgroupIndex * subgroupSize ) * 4u );
	workgroupOffset = ( workgroupId.x * ( 64u * 4u ) );
	let nodeConst0 = ( ( subgroupOffset + invocationSubgroupIndex ) + workgroupOffset );
	nodeVar0 = nodeConst0;
	nodeVar1 = array< vec4<f32>, 4 >( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 0.0, 0.0, 0.0, 0.0 ) );

	if ( ( workgroupId.x < ( 4u - 1u ) ) ) {


		for ( var currentSubgroupInBlock : u32 = 0u; currentSubgroupInBlock < 4u; currentSubgroupInBlock ++ ) {

			nodeVar1[ currentSubgroupInBlock ] = PrefixSumInputVec.value[ nodeVar0 ];
			nodeVar1[ currentSubgroupInBlock ].y = ( nodeVar1[ currentSubgroupInBlock ].y + nodeVar1[ currentSubgroupInBlock ].x );
			nodeVar1[ currentSubgroupInBlock ].z = ( nodeVar1[ currentSubgroupInBlock ].z + nodeVar1[ currentSubgroupInBlock ].y );
			nodeVar1[ currentSubgroupInBlock ].w = ( nodeVar1[ currentSubgroupInBlock ].w + nodeVar1[ currentSubgroupInBlock ].z );
			nodeVar0 = ( nodeVar0 + subgroupSize );

		}

		

	}


	if ( ( workgroupId.x == ( 4u - 1u ) ) ) {


		for ( var currentSubgroupInBlock : u32 = 0u; currentSubgroupInBlock < 4u; currentSubgroupInBlock ++ ) {


			if ( ( nodeVar0 < 1024u ) ) {

				nodeVar1[ currentSubgroupInBlock ] = PrefixSumInputVec.value[ nodeVar0 ];
				nodeVar1[ currentSubgroupInBlock ].y = ( nodeVar1[ currentSubgroupInBlock ].y + nodeVar1[ currentSubgroupInBlock ].x );
				nodeVar1[ currentSubgroupInBlock ].z = ( nodeVar1[ currentSubgroupInBlock ].z + nodeVar1[ currentSubgroupInBlock ].y );
				nodeVar1[ currentSubgroupInBlock ].w = ( nodeVar1[ currentSubgroupInBlock ].w + nodeVar1[ currentSubgroupInBlock ].z );
				nodeVar0 = ( nodeVar0 + subgroupSize );
				

			}


		}

		

	}

	nodeVar2 = 0.0;
	laneMask = ( subgroupSize - 1u );
	clockwiseShift = ( ( invocationSubgroupIndex + laneMask ) & laneMask );

	for ( var currentSubgroupInBlock : u32 = 0u; currentSubgroupInBlock < 4u; currentSubgroupInBlock ++ ) {

		prevAccGreatestValue = subgroupShuffle( subgroupInclusiveAdd( nodeVar1[ currentSubgroupInBlock ].w ), clockwiseShift );
		nodeVar1[ currentSubgroupInBlock ] = ( nodeVar1[ currentSubgroupInBlock ] + ( vec4<f32>( nodeVar2 ) + select( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( prevAccGreatestValue ), ( invocationSubgroupIndex != 0u ) ) ) );
		nodeVar2 = ( nodeVar2 + subgroupBroadcast( prevAccGreatestValue, 0u ) );

	}


	if ( ( invocationSubgroupIndex == 0u ) ) {

		WorkgroupArray_1703[ subgroupIndex ] = nodeVar2;
		

	}

	workgroupBarrier();
	nodeVar4 = 0u;
	nodeVar5 = 0u;
	subgroupSizeLog = countTrailingZeros( subgroupSize );
	spineSize = ( 64u >> subgroupSizeLog );
	spineSizeLog = countTrailingZeros( spineSize );
	subgroupAlignedSize = ( 1u << ( ( ( ( spineSizeLog + subgroupSizeLog ) - 1u ) / subgroupSizeLog ) * subgroupSizeLog ) );

	for ( var j : u32 = subgroupSize; j <= subgroupAlignedSize; j <<= subgroupSizeLog ) {

		let nodeConst1 = ( ( ( invocationLocalIndex + nodeVar4 ) << nodeVar5 ) - nodeVar4 );
		let nodeConst2 = ( nodeConst1 < spineSize );
		nodeVar7 = subgroupInclusiveAdd( select( 0.0, WorkgroupArray_1703[ nodeConst1 ], nodeConst2 ) );

		if ( nodeConst2 ) {

			WorkgroupArray_1703[ nodeConst1 ] = nodeVar7;
			

		}

		workgroupBarrier();

		if ( ( j != subgroupSize ) ) {

			let nodeConst3 = ( j >> subgroupSizeLog );
			let nodeConst4 = ( invocationLocalIndex + nodeConst3 );

			if ( ( ( nodeConst4 & ( j - 1u ) ) >= nodeConst3 ) ) {

				let nodeConst5 = ( nodeConst4 < spineSize );

				if ( ( nodeConst5 && ( ( ( nodeConst4 + 1u ) & ( nodeConst3 - 1u ) ) != 0u ) ) ) {

					WorkgroupArray_1703[ nodeConst4 ] = ( WorkgroupArray_1703[ nodeConst4 ] + select( 0.0, WorkgroupArray_1703[ ( ( ( nodeConst4 >> nodeVar5 ) << nodeVar5 ) - 1u ) ], nodeConst5 ) );
					

				}

				

			}

			

		} else {

			nodeVar4 = ( nodeVar4 + 1u );
			

		}

		nodeVar5 = ( nodeVar5 + subgroupSizeLog );

	}

	workgroupBarrier();
	nodeVar2 = ( select( 0.0, PrefixSumReduction.value[ ( workgroupId.x - 1u ) ], ( workgroupId.x != 0u ) ) + select( 0.0, WorkgroupArray_1703[ ( subgroupIndex - 1u ) ], ( subgroupIndex != 0u ) ) );
	nodeVar0 = nodeConst0;

	if ( ( workgroupId.x < ( 4u - 1u ) ) ) {


		for ( var currentSubgroupInBlock : u32 = 0u; currentSubgroupInBlock < 4u; currentSubgroupInBlock ++ ) {

			nodeVar11 = ( nodeVar1[ currentSubgroupInBlock ] + vec4<f32>( nodeVar2 ) );
			nodeVar12 = ( ( nodeVar0 * 4u ) + 0u );
			PrefixSumOutput.value[ nodeVar12 ] = nodeVar11.x;
			PrefixSumOutput.value[ ( nodeVar12 + 1u ) ] = nodeVar11.y;
			PrefixSumOutput.value[ ( nodeVar12 + 2u ) ] = nodeVar11.z;
			PrefixSumOutput.value[ ( nodeVar12 + 3u ) ] = nodeVar11.w;
			nodeVar0 = ( nodeVar0 + subgroupSize );

		}

		

	}


	if ( ( workgroupId.x == ( 4u - 1u ) ) ) {


		for ( var currentSubgroupInBlock : u32 = 0u; currentSubgroupInBlock < 4u; currentSubgroupInBlock ++ ) {


			if ( ( nodeVar0 < 1024u ) ) {

				nodeVar13 = ( ( nodeVar0 * 4u ) + 0u );
				nodeVar14 = ( nodeVar1[ currentSubgroupInBlock ] + vec4<f32>( nodeVar2 ) );
				PrefixSumOutput.value[ nodeVar13 ] = nodeVar14.x;
				PrefixSumOutput.value[ ( nodeVar13 + 1u ) ] = nodeVar14.y;
				PrefixSumOutput.value[ ( nodeVar13 + 2u ) ] = nodeVar14.z;
				PrefixSumOutput.value[ ( nodeVar13 + 3u ) ] = nodeVar14.w;
				nodeVar0 = ( nodeVar0 + subgroupSize );
				

			}


		}

		

	}


	

}
