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

struct objectStruct {
	nodeUniform2 : u32
};
@binding( 2 ) @group( 0 )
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


	// flow -> Attractor Particles / Initialize
	if ( instanceIndex >= object.nodeUniform2 ) { return; }

	nodeUniform0.value[ instanceIndex ] = ( ( vec3<f32>( fn5( ( instanceIndex + 1137694u ) ), fn5( ( instanceIndex + 10278376u ) ), fn5( ( instanceIndex + 1698950u ) ) ) - vec3<f32>( 0.5 ) ) * vec3<f32>( 5.0, 0.2, 5.0 ) );
	let nodeConst0 = ( ( fn5( ( instanceIndex + 9480299u ) ) * 3.141592653589793 ) * 2.0 );
	let nodeConst1 = sin( nodeConst0 );
	let nodeConst2 = ( fn5( ( instanceIndex + 10735195u ) ) * 3.141592653589793 );
	nodeUniform1.value[ instanceIndex ] = ( vec3<f32>( ( nodeConst1 * sin( nodeConst2 ) ), cos( nodeConst0 ), ( nodeConst1 * cos( nodeConst2 ) ) ) * vec3<f32>( 0.05 ) );

	

}
