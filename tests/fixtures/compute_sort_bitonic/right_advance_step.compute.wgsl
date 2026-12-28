// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct NextBlockHeightStruct {
	value : array< u32 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> NextBlockHeight : NextBlockHeightStruct;

struct TheInfoStruct {
	value : array< u32 >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> TheInfo : TheInfoStruct;

struct objectStruct {
	nodeUniform2 : u32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : u32;
var<private> nodeVar1 : u32;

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
	if ( instanceIndex >= object.nodeUniform2 ) { return; }

	nodeVar0 = NextBlockHeight.value[ 0u ];
	nodeVar1 = TheInfo.value[ 2u ];
	nodeVar0 = ( nodeVar0 / 2u );

	if ( ( nodeVar0 == 1u ) ) {

		nodeVar1 = ( nodeVar1 * 2u );

		if ( ( nodeVar1 == 32768u ) ) {

			TheInfo.value[ 0u ] = 0u;
			nodeVar0 = 0u;
			

		} else {

			TheInfo.value[ 0u ] = 3u;
			nodeVar0 = nodeVar1;
			

		}

		

	} else {

		TheInfo.value[ 0u ] = 4u;
		

	}

	NextBlockHeight.value[ 0u ] = nodeVar0;
	TheInfo.value[ 2u ] = nodeVar1;

	

}
