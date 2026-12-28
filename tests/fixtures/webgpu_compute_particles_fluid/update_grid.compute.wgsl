// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs

struct StructType0 {
	x : atomic< i32 >,
	y : atomic< i32 >,
	z : atomic< i32 >,
	mass : atomic< i32 >
};


// uniforms

struct nodeUniform0Struct {
	value : array< StructType0 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> nodeUniform0 : nodeUniform0Struct;

struct nodeUniform1Struct {
	value : array< vec4<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> nodeUniform1 : nodeUniform1Struct;

struct objectStruct {
	nodeUniform2 : u32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;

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


	// flow -> Fluid Simulation / Update Grid
	if ( instanceIndex >= object.nodeUniform2 ) { return; }

	let nodeConst0 = atomicExchange( &nodeUniform0.value[ instanceIndex ].mass, 0 );
	let nodeConst1 = ( f32( nodeConst0 ) / 10000000.0 );
	let nodeConst2 = atomicExchange( &nodeUniform0.value[ instanceIndex ].x, 0 );
	let nodeConst3 = atomicExchange( &nodeUniform0.value[ instanceIndex ].y, 0 );
	let nodeConst4 = atomicExchange( &nodeUniform0.value[ instanceIndex ].z, 0 );

	if ( ( nodeConst1 <= 0.0 ) ) {

		return;
		

	}

	nodeVar0 = ( ( f32( nodeConst2 ) / 10000000.0 ) / nodeConst1 );
	nodeVar1 = ( ( f32( nodeConst3 ) / 10000000.0 ) / nodeConst1 );
	nodeVar2 = ( ( f32( nodeConst4 ) / 10000000.0 ) / nodeConst1 );
	let nodeConst5 = ( i32( instanceIndex ) / 4096 );

	if ( ( ( nodeConst5 < 1 ) || ( nodeConst5 > ( 64 - 2 ) ) ) ) {

		nodeVar0 = 0.0;
		

	}

	let nodeConst6 = ( ( i32( instanceIndex ) / 64 ) % 64 );

	if ( ( ( nodeConst6 < 1 ) || ( nodeConst6 > ( 64 - 2 ) ) ) ) {

		nodeVar1 = 0.0;
		

	}

	let nodeConst7 = ( i32( instanceIndex ) % 64 );

	if ( ( ( nodeConst7 < 1 ) || ( nodeConst7 > ( 64 - 2 ) ) ) ) {

		nodeVar2 = 0.0;
		

	}

	nodeUniform1.value[ instanceIndex ] = vec4<f32>( nodeVar0, nodeVar1, nodeVar2, nodeConst1 );

	

}
