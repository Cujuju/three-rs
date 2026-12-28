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

struct ElementsStruct {
	value : array< u32 >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> Elements : ElementsStruct;

struct TempStruct {
	value : array< u32 >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> Temp : TempStruct;

struct objectStruct {
	nodeUniform4 : u32
};
@binding( 4 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : u32;
var<private> nodeVar1 : u32;

// codes
fn fn142 ( index : u32, blockHeight : u32 ) -> vec2<u32> {

	

	let nodeConst0 = ( blockHeight / 2u );
	var nodeVar0 : vec2<u32> = vec2<u32>( ( index % nodeConst0 ), ( ( blockHeight - ( index % nodeConst0 ) ) - 1u ) );
	let nodeConst1 = ( ( ( index * 2u ) / blockHeight ) * blockHeight );
	nodeVar0.x = ( nodeVar0.x + nodeConst1 );
	nodeVar0.y = ( nodeVar0.y + nodeConst1 );

	return nodeVar0;

}


fn fn143 ( index : u32, blockHeight : u32 ) -> vec2<u32> {

	

	let nodeConst0 = ( blockHeight / 2u );
	var nodeVar0 : vec2<u32> = vec2<u32>( ( index % nodeConst0 ), ( ( index % nodeConst0 ) + nodeConst0 ) );
	let nodeConst1 = ( ( ( index * 2u ) / blockHeight ) * blockHeight );
	nodeVar0.x = ( nodeVar0.x + nodeConst1 );
	nodeVar0.y = ( nodeVar0.y + nodeConst1 );

	return nodeVar0;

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


	// flow -> Bitonic Sort / Compare and Swap
	if ( instanceIndex >= object.nodeUniform4 ) { return; }

	nodeVar0 = NextBlockHeight.value[ 0u ];
	nodeVar1 = TheInfo.value[ 0u ];

	if ( ( nodeVar1 == 3u ) ) {

		let nodeConst0 = fn142( instanceIndex, nodeVar0 );

		if ( ( Elements.value[ nodeConst0.y ] < Elements.value[ nodeConst0.x ] ) ) {

			Temp.value[ nodeConst0.x ] = Elements.value[ nodeConst0.y ];
			Temp.value[ nodeConst0.y ] = Elements.value[ nodeConst0.x ];
			

		} else {

			Temp.value[ nodeConst0.x ] = Elements.value[ nodeConst0.x ];
			Temp.value[ nodeConst0.y ] = Elements.value[ nodeConst0.y ];
			

		}

		

	} else {


		if ( ( nodeVar1 == 4u ) ) {

			let nodeConst1 = fn143( instanceIndex, nodeVar0 );

			if ( ( Elements.value[ nodeConst1.y ] < Elements.value[ nodeConst1.x ] ) ) {

				Temp.value[ nodeConst1.x ] = Elements.value[ nodeConst1.y ];
				Temp.value[ nodeConst1.y ] = Elements.value[ nodeConst1.x ];
				

			} else {

				Temp.value[ nodeConst1.x ] = Elements.value[ nodeConst1.x ];
				Temp.value[ nodeConst1.y ] = Elements.value[ nodeConst1.y ];
				

			}

			

		}

		

	}


	

}
