// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform0Struct {
	value : array< vec2<f32> >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> nodeUniform0 : nodeUniform0Struct;

struct objectStruct {
	nodeUniform1 : u32
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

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


	// flow -> Points / Initialize Positions
	if ( instanceIndex >= object.nodeUniform1 ) { return; }

	let nodeConst0 = f32( instanceIndex );
	let nodeConst1 = ( ( nodeConst0 * 0.005 ) * 6.283185307179586 );
	let nodeConst2 = ( ( nodeConst0 * 1e-8 ) + 1e-7 );
	nodeUniform0.value[ instanceIndex ] = vec2<f32>( ( sin( nodeConst1 ) * nodeConst2 ), ( cos( nodeConst1 ) * nodeConst2 ) );

	

}
