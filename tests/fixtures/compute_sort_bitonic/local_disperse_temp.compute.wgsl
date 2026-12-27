// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals
var<workgroup> WorkgroupArray_960: array< u32, 128 >;

// structs


// uniforms

struct TempStorageStruct {
	value : array< u32 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> TempStorage : TempStorageStruct;

// vars


// codes
fn fn143 ( index : u32, blockHeight : u32 ) -> vec2<u32> {

	

	let nodeConst0 = ( blockHeight / 2u );
	var nodeVar0 : vec2<u32> = vec2<u32>( ( index % nodeConst0 ), ( ( index % nodeConst0 ) + nodeConst0 ) );
	let nodeConst1 = ( ( ( index * 2u ) / blockHeight ) * blockHeight );
	nodeVar0.x = ( nodeVar0.x + nodeConst1 );
	nodeVar0.y = ( nodeVar0.y + nodeConst1 );

	return nodeVar0;

}




@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( local_invocation_index ) invocationLocalIndex : u32,
	@builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32>,
	@builtin( subgroup_size ) subgroupSize : u32 ) {

	// local vars
	
	var nodeVar0 : u32;
	var nodeVar2 : u32;
	var nodeVar3 : u32;


	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Bitonic Sort / Local Disperse
	nodeVar0 = ( ( 64u * 2u ) * workgroupId.x );
	let nodeConst0 = ( invocationLocalIndex * 2u );
	WorkgroupArray_960[ nodeConst0 ] = TempStorage.value[ ( nodeVar0 + nodeConst0 ) ];
	let nodeConst1 = ( ( invocationLocalIndex * 2u ) + 1u );
	WorkgroupArray_960[ nodeConst1 ] = TempStorage.value[ ( nodeVar0 + nodeConst1 ) ];
	workgroupBarrier();
	var nodeVar1 : u32 = 128u;

	for ( var i : u32 = nodeVar1; i > 1u; i >>= 1 ) {

		workgroupBarrier();
		let nodeConst2 = fn143( invocationLocalIndex, nodeVar1 );
		nodeVar2 = WorkgroupArray_960[ nodeConst2.x ];
		nodeVar3 = WorkgroupArray_960[ nodeConst2.y ];
		WorkgroupArray_960[ nodeConst2.x ] = min( nodeVar2, nodeVar3 );
		WorkgroupArray_960[ nodeConst2.y ] = max( nodeVar2, nodeVar3 );
		nodeVar1 = ( nodeVar1 / 2u );

	}

	workgroupBarrier();
	TempStorage.value[ ( nodeVar0 + nodeConst0 ) ] = WorkgroupArray_960[ nodeConst0 ];
	TempStorage.value[ ( nodeVar0 + nodeConst1 ) ] = WorkgroupArray_960[ nodeConst1 ];

	

}
