// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct PrefixSumInputStruct {
	value : array< f32 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> PrefixSumInput : PrefixSumInputStruct;

struct PrefixSumOutputStruct {
	value : array< f32 >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> PrefixSumOutput : PrefixSumOutputStruct;

struct objectStruct {
	nodeUniform2 : u32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> sum : f32;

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


	// flow -> Prefix Sum / Single Thread
	if ( instanceIndex >= object.nodeUniform2 ) { return; }

	sum = 0.0;

	for ( var i : u32 = 0u; i < 4096u; i ++ ) {

		sum = ( sum + PrefixSumInput.value[ i ] );
		PrefixSumOutput.value[ i ] = sum;

	}


	

}
