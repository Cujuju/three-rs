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

struct nodeUniform1Struct {
	value : array< vec3<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform2Struct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform3Struct {
	value : array< vec4<f32> >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> nodeUniform3 : nodeUniform3Struct;

struct objectStruct {
	nodeUniform4 : u32
};
@binding( 4 ) @group( 0 )
var<uniform> object : objectStruct;

// vars


// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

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


	// flow -> Init Particles
	if ( instanceIndex >= object.nodeUniform4 ) { return; }

	let nodeConst0 = fn5( instanceIndex );
	nodeUniform0.value[ instanceIndex ].x = ( ( nodeConst0 * 100.0 ) + -50.0 );
	let nodeConst1 = fn5( ( instanceIndex + 1137694u ) );
	nodeUniform0.value[ instanceIndex ].y = ( ( nodeConst1 * 500.0 ) + 3.0 );
	nodeUniform0.value[ instanceIndex ].z = ( ( fn5( ( instanceIndex + 10278376u ) ) * 100.0 ) + -50.0 );
	nodeUniform1.value[ instanceIndex ] = vec3<f32>( ( ( fn5( ( instanceIndex + 0u ) ) * 0.8 ) + 0.2 ) );
	nodeUniform2.value[ instanceIndex ] = vec3<f32>( 1000.0, 10000.0, 1000.0 );
	nodeUniform3.value[ instanceIndex ].y = ( ( nodeConst1 * -0.1 ) + -0.02 );
	nodeUniform3.value[ instanceIndex ].x = nodeUniform0.value[ instanceIndex ].x;
	nodeUniform3.value[ instanceIndex ].z = nodeUniform0.value[ instanceIndex ].z;
	nodeUniform3.value[ instanceIndex ].w = nodeConst0;

	

}
