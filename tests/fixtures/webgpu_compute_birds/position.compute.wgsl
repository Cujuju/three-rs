// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct positionStorageStruct {
	value : array< vec3<f32> >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> positionStorage : positionStorageStruct;

struct velocityStorageStruct {
	value : array< vec3<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> velocityStorage : velocityStorageStruct;

struct phaseStorageStruct {
	value : array< f32 >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> phaseStorage : phaseStorageStruct;

struct objectStruct {
	deltaTime : f32,
	nodeUniform4 : u32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars


// codes
fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }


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


	// flow -> Birds Position
	if ( instanceIndex >= object.nodeUniform4 ) { return; }

	positionStorage.value[ instanceIndex ] = ( positionStorage.value[ instanceIndex ] + ( ( velocityStorage.value[ instanceIndex ] * vec3<f32>( object.deltaTime ) ) * vec3<f32>( 15.0 ) ) );
	phaseStorage.value[ instanceIndex ] = tsl_mod_float( ( ( ( phaseStorage.value[ instanceIndex ] + object.deltaTime ) + ( ( length( velocityStorage.value[ instanceIndex ].xz ) * object.deltaTime ) * 3.0 ) ) + ( ( max( velocityStorage.value[ instanceIndex ].y, 0.0 ) * object.deltaTime ) * 6.0 ) ), 62.83 );

	

}
