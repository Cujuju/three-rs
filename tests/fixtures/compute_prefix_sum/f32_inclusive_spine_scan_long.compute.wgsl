// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals
var<workgroup> WorkgroupArray_1703: array< f32, 16 >;

// structs


// uniforms

struct PrefixSumReductionStruct {
	value : array< f32 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> PrefixSumReduction : PrefixSumReductionStruct;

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
	
	var spinePartitionSize : u32;
	var spineAlignedSize : u32;
	var nodeVar0 : array< f32, 16 >;
	var previousReduction : f32;
	var unvectorizedSubgroupOffset : u32;
	var s_offset : u32;
	var subgroupSizeLog : u32;
	var spineSize : u32;
	var spineSizeLog : u32;
	var subgroupAlignedSize : u32;
	var prev : f32;
	var nodeVar2 : u32;
	var nodeVar3 : u32;
	var nodeVar4 : f32;
	var nodeVar5 : u32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar9 : f32;


	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Prefix Sum / Spine Scan Long
	spinePartitionSize = 1024u;
	spineAlignedSize = ( ( spinePartitionSize + 4u ) - 1u );
	spineAlignedSize = ( spineAlignedSize / spinePartitionSize );
	spineAlignedSize = ( spineAlignedSize * spinePartitionSize );
	nodeVar0 = array< f32, 16 >( 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0 );
	previousReduction = 0.0;
	unvectorizedSubgroupOffset = ( ( subgroupIndex * subgroupSize ) * 16u );
	s_offset = ( unvectorizedSubgroupOffset + invocationSubgroupIndex );
	subgroupSizeLog = countTrailingZeros( subgroupSize );
	spineSize = ( 64u >> subgroupSizeLog );
	spineSizeLog = countTrailingZeros( spineSize );
	subgroupAlignedSize = ( 1u << ( ( ( ( spineSizeLog + subgroupSizeLog ) - 1u ) / subgroupSizeLog ) * subgroupSizeLog ) );

	for ( var j : u32 = 0u; j < spineAlignedSize; j += spinePartitionSize ) {

		var nodeVar1 : u32 = ( s_offset + j );

		for ( var k : u32 = 0u; k < 16u; k ++ ) {


			if ( ( nodeVar1 < 4u ) ) {

				nodeVar0[ k ] = PrefixSumReduction.value[ nodeVar1 ];
				

			}

			nodeVar1 = ( nodeVar1 + subgroupSize );

		}

		prev = 0.0;

		for ( var k : u32 = 0u; k < 16u; k += 1u ) {

			nodeVar0[ k ] = ( subgroupInclusiveAdd( nodeVar0[ k ] ) + prev );
			prev = subgroupShuffle( nodeVar0[ k ], ( subgroupSize - 1u ) );

		}


		if ( ( invocationSubgroupIndex == ( subgroupSize - 1u ) ) ) {

			WorkgroupArray_1703[ subgroupIndex ] = prev;
			

		}

		workgroupBarrier();
		nodeVar2 = 0u;
		nodeVar3 = 0u;

		for ( var j : u32 = subgroupSize; j <= subgroupAlignedSize; j <<= subgroupSizeLog ) {

			let nodeConst0 = ( j != subgroupSize );
			let nodeConst1 = ( ( ( invocationLocalIndex + nodeVar2 ) << nodeVar3 ) - select( 0u, 1u, nodeConst0 ) );
			let nodeConst2 = ( nodeConst1 < spineSize );
			nodeVar6 = subgroupInclusiveAdd( select( 0.0, WorkgroupArray_1703[ nodeConst1 ], nodeConst2 ) );

			if ( nodeConst2 ) {

				WorkgroupArray_1703[ nodeConst1 ] = nodeVar6;
				

			}

			workgroupBarrier();

			if ( nodeConst0 ) {

				let nodeConst3 = ( j >> subgroupSizeLog );
				let nodeConst4 = ( invocationLocalIndex + nodeConst3 );

				if ( ( ( nodeConst4 & ( j - 1u ) ) >= nodeConst3 ) ) {

					let nodeConst5 = ( nodeConst4 < spineSize );

					if ( ( nodeConst5 && ( ( ( nodeConst4 + 1u ) & ( nodeConst3 - 1u ) ) != 0u ) ) ) {

						WorkgroupArray_1703[ nodeConst4 ] = ( WorkgroupArray_1703[ nodeConst4 ] + select( 0.0, WorkgroupArray_1703[ ( ( ( nodeConst4 >> nodeVar3 ) << nodeVar3 ) - 1u ) ], nodeConst5 ) );
						

					}

					

				}

				

			} else {

				nodeVar2 = ( nodeVar2 + 1u );
				

			}

			nodeVar3 = ( nodeVar3 + subgroupSizeLog );

		}

		workgroupBarrier();
		var nodeVar8 : u32 = ( s_offset + j );

		for ( var k : u32 = 0u; k < 16u; k ++ ) {


			if ( ( nodeVar8 < 4u ) ) {

				PrefixSumReduction.value[ nodeVar8 ] = ( nodeVar0[ k ] + ( select( 0.0, WorkgroupArray_1703[ ( subgroupIndex - 1u ) ], ( subgroupIndex != 0u ) ) + previousReduction ) );
				

			}

			nodeVar8 = ( nodeVar8 + subgroupSize );

		}

		previousReduction = ( previousReduction + subgroupBroadcast( WorkgroupArray_1703[ ( spineSize - 1u ) ], 0u ) );
		workgroupBarrier();

	}


	

}
