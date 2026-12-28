// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct ElementsStruct {
	value : array< u32 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> Elements : ElementsStruct;

struct BitonicSortInfoStruct {
	value : array< u32 >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> BitonicSortInfo : BitonicSortInfoStruct;

struct TempStorageStruct {
	value : array< u32 >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> TempStorage : TempStorageStruct;

struct objectStruct {
	nodeUniform3 : u32
};
@binding( 3 ) @group( 0 )
var<uniform> object : objectStruct;

// vars


// codes
fn fn142 ( index : u32, blockHeight : u32 ) -> vec2<u32> {

	

	let nodeConst0 = ( blockHeight / 2u );
	var nodeVar0 : vec2<u32> = vec2<u32>( ( index % nodeConst0 ), ( ( blockHeight - ( index % nodeConst0 ) ) - 1u ) );
	let nodeConst1 = ( ( ( index * 2u ) / blockHeight ) * blockHeight );
	nodeVar0.x = ( nodeVar0.x + nodeConst1 );
	nodeVar0.y = ( nodeVar0.y + nodeConst1 );

	return nodeVar0;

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


	// flow -> Bitonic Sort / Global Flip
	if ( instanceIndex >= object.nodeUniform3 ) { return; }

	let nodeConst0 = fn142( instanceIndex, BitonicSortInfo.value[ 1u ] );
	Elements.value[ nodeConst0.x ] = min( TempStorage.value[ nodeConst0.x ], TempStorage.value[ nodeConst0.y ] );
	Elements.value[ nodeConst0.y ] = max( TempStorage.value[ nodeConst0.x ], TempStorage.value[ nodeConst0.y ] );

	

}
