// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct BitonicSortInfoStruct {
	value : array< u32 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> BitonicSortInfo : BitonicSortInfoStruct;

struct objectStruct {
	nodeUniform1 : u32
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;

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


	// flow -> Bitonic Sort / Advance Step
	if ( instanceIndex >= object.nodeUniform1 ) { return; }


	if ( ( BitonicSortInfo.value[ 0u ] == 1u ) ) {

		BitonicSortInfo.value[ 0u ] = 3u;
		BitonicSortInfo.value[ 1u ] = 256u;
		BitonicSortInfo.value[ 2u ] = 256u;
		

	} else {


		if ( ( BitonicSortInfo.value[ 0u ] == 2u ) ) {

			BitonicSortInfo.value[ 0u ] = 3u;
			let nodeConst0 = ( BitonicSortInfo.value[ 2u ] * 2u );
			BitonicSortInfo.value[ 1u ] = nodeConst0;
			BitonicSortInfo.value[ 2u ] = nodeConst0;
			

		} else {

			let nodeConst1 = ( BitonicSortInfo.value[ 1u ] / 2u );
			BitonicSortInfo.value[ 0u ] = u32( select( 4.0, 2.0, ( nodeConst1 <= 128u ) ) );
			BitonicSortInfo.value[ 1u ] = nodeConst1;
			

		}

		

	}


	

}
