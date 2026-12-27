// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct PrefixSumReductionStruct {
	value : array< f32 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> PrefixSumReduction : PrefixSumReductionStruct;

// vars


// codes


@compute @workgroup_size( 4, 1, 1 )
fn main( @builtin( subgroup_invocation_id ) invocationSubgroupIndex : u32,
	@builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32>,
	@builtin( subgroup_size ) subgroupSize : u32 ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 4 * numWorkgroups.x )
		+ globalId.z * ( 4 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Prefix Sum / Spine Scan Short
	PrefixSumReduction.value[ invocationSubgroupIndex ] = subgroupInclusiveAdd( PrefixSumReduction.value[ invocationSubgroupIndex ] );

	

}
