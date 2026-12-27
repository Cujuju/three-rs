// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform0Struct {
	value : array< vec2<u32> >
};
@binding( 0 ) @group( 0 )
var<storage, read> nodeUniform0 : nodeUniform0Struct;

struct nodeUniform1Struct {
	value : array< vec4<i32> >
};
@binding( 1 ) @group( 0 )
var<storage, read> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform2Struct {
	value : array< u32 >
};
@binding( 2 ) @group( 0 )
var<storage, read> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform3Struct {
	value : array< vec4<f32> >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> nodeUniform3 : nodeUniform3Struct;

struct nodeUniform4Struct {
	value : array< vec4<f32> >
};
@binding( 4 ) @group( 0 )
var<storage, read> nodeUniform4 : nodeUniform4Struct;

struct nodeUniform5Struct {
	value : array< vec4<f32> >
};
@binding( 5 ) @group( 0 )
var<storage, read_write> nodeUniform5 : nodeUniform5Struct;

struct objectStruct {
	nodeUniform6 : u32
};
@binding( 6 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;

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


	// flow -> Seam Stitch / Limit
	if ( instanceIndex >= object.nodeUniform6 ) { return; }

	nodeVar0 = vec3<f32>( 1e30, 1e30, 1e30 );
	nodeVar1 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : u32 = nodeUniform0.value[ instanceIndex ].x; i < ( nodeUniform0.value[ instanceIndex ].x + nodeUniform0.value[ instanceIndex ].y ); i ++ ) {

		nodeVar2 = vec3<f32>( 0.0, 0.0, 0.0 );
		let nodeConst0 = ( nodeUniform2.value[ i ] >> 3u );

		if ( ( nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 0u ) ].x >= 0 ) ) {

			nodeVar2 = ( nodeVar2 + ( nodeUniform3.value[ nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 0u ) ].x ].xyz * vec3<f32>( ( ( 1.0 - nodeUniform4.value[ nodeConst0 ].xy.x ) * ( 1.0 - nodeUniform4.value[ nodeConst0 ].xy.y ) ) ) ) );
			

		}


		if ( ( nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 0u ) ].y >= 0 ) ) {

			nodeVar2 = ( nodeVar2 + ( nodeUniform3.value[ nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 0u ) ].y ].xyz * vec3<f32>( ( nodeUniform4.value[ nodeConst0 ].xy.x * ( 1.0 - nodeUniform4.value[ nodeConst0 ].xy.y ) ) ) ) );
			

		}


		if ( ( nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 0u ) ].z >= 0 ) ) {

			nodeVar2 = ( nodeVar2 + ( nodeUniform3.value[ nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 0u ) ].z ].xyz * vec3<f32>( ( ( 1.0 - nodeUniform4.value[ nodeConst0 ].xy.x ) * nodeUniform4.value[ nodeConst0 ].xy.y ) ) ) );
			

		}


		if ( ( nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 0u ) ].w >= 0 ) ) {

			nodeVar2 = ( nodeVar2 + ( nodeUniform3.value[ nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 0u ) ].w ].xyz * vec3<f32>( ( nodeUniform4.value[ nodeConst0 ].xy.x * nodeUniform4.value[ nodeConst0 ].xy.y ) ) ) );
			

		}

		nodeVar3 = vec3<f32>( 0.0, 0.0, 0.0 );

		if ( ( nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 1u ) ].x >= 0 ) ) {

			nodeVar3 = ( nodeVar3 + ( nodeUniform3.value[ nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 1u ) ].x ].xyz * vec3<f32>( ( ( 1.0 - nodeUniform4.value[ nodeConst0 ].zw.x ) * ( 1.0 - nodeUniform4.value[ nodeConst0 ].zw.y ) ) ) ) );
			

		}


		if ( ( nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 1u ) ].y >= 0 ) ) {

			nodeVar3 = ( nodeVar3 + ( nodeUniform3.value[ nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 1u ) ].y ].xyz * vec3<f32>( ( nodeUniform4.value[ nodeConst0 ].zw.x * ( 1.0 - nodeUniform4.value[ nodeConst0 ].zw.y ) ) ) ) );
			

		}


		if ( ( nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 1u ) ].z >= 0 ) ) {

			nodeVar3 = ( nodeVar3 + ( nodeUniform3.value[ nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 1u ) ].z ].xyz * vec3<f32>( ( ( 1.0 - nodeUniform4.value[ nodeConst0 ].zw.x ) * nodeUniform4.value[ nodeConst0 ].zw.y ) ) ) );
			

		}


		if ( ( nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 1u ) ].w >= 0 ) ) {

			nodeVar3 = ( nodeVar3 + ( nodeUniform3.value[ nodeUniform1.value[ ( ( nodeConst0 * 2u ) + 1u ) ].w ].xyz * vec3<f32>( ( nodeUniform4.value[ nodeConst0 ].zw.x * nodeUniform4.value[ nodeConst0 ].zw.y ) ) ) );
			

		}

		nodeVar0 = min( nodeVar0, min( nodeVar2, nodeVar3 ) );
		nodeVar1 = max( nodeVar1, max( nodeVar2, nodeVar3 ) );

	}

	nodeUniform5.value[ ( instanceIndex * 2u ) ] = vec4<f32>( nodeVar0, 0.0 );
	nodeUniform5.value[ ( ( instanceIndex * 2u ) + 1u ) ] = vec4<f32>( nodeVar1, 0.0 );

	

}
