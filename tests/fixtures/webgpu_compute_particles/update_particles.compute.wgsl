// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform0Struct {
	value : array< vec3<f32> >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> nodeUniform0 : nodeUniform0Struct;

struct nodeUniform2Struct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> nodeUniform2 : nodeUniform2Struct;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : u32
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


	// flow -> Update Particles
	if ( instanceIndex >= object.nodeUniform5 ) { return; }

	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec3<f32>( 0.0, object.nodeUniform1, 0.0 ) );
	nodeUniform2.value[ instanceIndex ] = ( nodeUniform2.value[ instanceIndex ] + nodeUniform0.value[ instanceIndex ] );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] * vec3<f32>( object.nodeUniform3 ) );

	if ( ( nodeUniform2.value[ instanceIndex ].y < 0.0 ) ) {

		nodeUniform2.value[ instanceIndex ].y = 0.0;
		nodeUniform0.value[ instanceIndex ].y = ( ( - nodeUniform0.value[ instanceIndex ].y ) * object.nodeUniform4 );
		nodeUniform0.value[ instanceIndex ].x = ( nodeUniform0.value[ instanceIndex ].x * 0.9 );
		nodeUniform0.value[ instanceIndex ].z = ( nodeUniform0.value[ instanceIndex ].z * 0.9 );
		

	}


	

}
