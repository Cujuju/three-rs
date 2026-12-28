// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals
var<workgroup> WorkgroupArray_2447: array< i32, 16 >;

// structs


// uniforms

struct PrefixSumInputVecStruct {
	value : array< vec4<i32> >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> PrefixSumInputVec : PrefixSumInputVecStruct;

struct PrefixSumReductionStruct {
	value : array< i32 >
};
@binding( 1 ) @group( 0 )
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
	
	var subgroupOffset : u32;
	var threadSubgroupOffset : u32;
	var workgroupOffset : u32;
	var startThreadBase : u32;
	var startThread : u32;
	var nodeVar1 : vec4<i32>;
	var subgroupSizeLog : u32;
	var spineSize : u32;
	var spineSizeLog : u32;
	var subgroupAlignedSize : u32;
	var isValidSubgroupIndex : bool;
	var nodeVar3 : i32;
	var t : i32;


	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Prefix Sum / Reduce
	subgroupOffset = ( ( subgroupIndex * subgroupSize ) * 4u );
	threadSubgroupOffset = ( subgroupOffset + invocationSubgroupIndex );
	workgroupOffset = ( workgroupId.x * ( 64u * 4u ) );
	startThreadBase = ( threadSubgroupOffset + workgroupOffset );
	startThread = startThreadBase;
	var nodeVar0 : i32 = 0;

	if ( ( workgroupId.x < ( 4u - 1u ) ) ) {


		for ( var currentSubgroupInBlock : u32 = 0u; currentSubgroupInBlock < 4u; currentSubgroupInBlock ++ ) {

			nodeVar0 = i32( ( f32( nodeVar0 ) + dot( vec4<f32>( vec4<i32>( 1, 1, 1, 1 ) ), vec4<f32>( PrefixSumInputVec.value[ startThread ] ) ) ) );
			startThread = ( startThread + subgroupSize );

		}

		

	}


	if ( ( workgroupId.x == ( 4u - 1u ) ) ) {


		for ( var currentSubgroupInBlock : u32 = 0u; currentSubgroupInBlock < 4u; currentSubgroupInBlock ++ ) {

			nodeVar0 = i32( ( f32( nodeVar0 ) + dot( vec4<f32>( select( vec4<i32>( 0, 0, 0, 0 ), PrefixSumInputVec.value[ startThread ], ( startThread < 1024u ) ) ), vec4<f32>( vec4<i32>( 1, 1, 1, 1 ) ) ) ) );
			startThread = ( startThread + subgroupSize );

		}

		

	}

	nodeVar0 = subgroupAdd( nodeVar0 );

	if ( ( invocationSubgroupIndex == 0u ) ) {

		WorkgroupArray_2447[ subgroupIndex ] = nodeVar0;
		

	}

	workgroupBarrier();
	var nodeVar2 : u32 = 0u;
	subgroupSizeLog = countTrailingZeros( subgroupSize );
	spineSize = ( 64u >> subgroupSizeLog );
	spineSizeLog = countTrailingZeros( spineSize );
	subgroupAlignedSize = ( 1u << ( ( ( ( spineSizeLog + subgroupSizeLog ) - 1u ) / subgroupSizeLog ) * subgroupSizeLog ) );

	for ( var j : u32 = subgroupSize; j <= subgroupAlignedSize; j <<= subgroupSizeLog ) {

		let nodeConst0 = ( ( ( invocationLocalIndex + 1u ) << nodeVar2 ) - 1u );
		isValidSubgroupIndex = ( nodeConst0 < spineSize );
		t = subgroupAdd( select( 0, WorkgroupArray_2447[ nodeConst0 ], isValidSubgroupIndex ) );

		if ( isValidSubgroupIndex ) {

			WorkgroupArray_2447[ nodeConst0 ] = t;
			

		}

		workgroupBarrier();
		nodeVar2 = ( nodeVar2 + subgroupSizeLog );

	}


	if ( ( invocationLocalIndex == 0u ) ) {

		PrefixSumReduction.value[ workgroupId.x ] = WorkgroupArray_2447[ ( spineSize - 1u ) ];
		

	}


	

}
