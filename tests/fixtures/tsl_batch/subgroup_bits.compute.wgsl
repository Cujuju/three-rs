// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform0Struct {
	value : array< u32 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> nodeUniform0 : nodeUniform0Struct;

// vars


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


	// flow -> subgroup_bits
	workgroupBarrier();
	nodeUniform0.value[ instanceIndex ] = ( ( ( ( ( ( subgroupAnd( instanceIndex ) + subgroupOr( instanceIndex ) ) + subgroupXor( instanceIndex ) ) + u32( subgroupAll( ( instanceIndex < 32u ) ) ) ) + u32( subgroupAny( ( instanceIndex == 3u ) ) ) ) + u32( subgroupElect() ) ) + subgroupBallot( ( instanceIndex > 7u ) ).x );

	

}
