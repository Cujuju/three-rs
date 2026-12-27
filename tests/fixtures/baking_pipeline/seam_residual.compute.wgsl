// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform0Struct {
	value : array< vec4<i32> >
};
@binding( 0 ) @group( 0 )
var<storage, read> nodeUniform0 : nodeUniform0Struct;

struct nodeUniform1Struct {
	value : array< vec4<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform2Struct {
	value : array< vec4<f32> >
};
@binding( 2 ) @group( 0 )
var<storage, read> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform3Struct {
	value : array< vec4<f32> >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> nodeUniform3 : nodeUniform3Struct;

struct nodeUniform4Struct {
	value : array< f32 >
};
@binding( 4 ) @group( 0 )
var<storage, read> nodeUniform4 : nodeUniform4Struct;

struct objectStruct {
	nodeUniform5 : u32
};
@binding( 5 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;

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


	// flow -> Seam Stitch / Residual
	if ( instanceIndex >= object.nodeUniform5 ) { return; }

	nodeVar0 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( nodeUniform0.value[ ( ( instanceIndex * 2u ) + 0u ) ].x >= 0 ) ) {

		nodeVar0 = ( nodeVar0 + ( nodeUniform1.value[ nodeUniform0.value[ ( ( instanceIndex * 2u ) + 0u ) ].x ].xyz * vec3<f32>( ( ( 1.0 - nodeUniform2.value[ instanceIndex ].xy.x ) * ( 1.0 - nodeUniform2.value[ instanceIndex ].xy.y ) ) ) ) );
		

	}


	if ( ( nodeUniform0.value[ ( ( instanceIndex * 2u ) + 0u ) ].y >= 0 ) ) {

		nodeVar0 = ( nodeVar0 + ( nodeUniform1.value[ nodeUniform0.value[ ( ( instanceIndex * 2u ) + 0u ) ].y ].xyz * vec3<f32>( ( nodeUniform2.value[ instanceIndex ].xy.x * ( 1.0 - nodeUniform2.value[ instanceIndex ].xy.y ) ) ) ) );
		

	}


	if ( ( nodeUniform0.value[ ( ( instanceIndex * 2u ) + 0u ) ].z >= 0 ) ) {

		nodeVar0 = ( nodeVar0 + ( nodeUniform1.value[ nodeUniform0.value[ ( ( instanceIndex * 2u ) + 0u ) ].z ].xyz * vec3<f32>( ( ( 1.0 - nodeUniform2.value[ instanceIndex ].xy.x ) * nodeUniform2.value[ instanceIndex ].xy.y ) ) ) );
		

	}


	if ( ( nodeUniform0.value[ ( ( instanceIndex * 2u ) + 0u ) ].w >= 0 ) ) {

		nodeVar0 = ( nodeVar0 + ( nodeUniform1.value[ nodeUniform0.value[ ( ( instanceIndex * 2u ) + 0u ) ].w ].xyz * vec3<f32>( ( nodeUniform2.value[ instanceIndex ].xy.x * nodeUniform2.value[ instanceIndex ].xy.y ) ) ) );
		

	}

	nodeVar1 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( nodeUniform0.value[ ( ( instanceIndex * 2u ) + 1u ) ].x >= 0 ) ) {

		nodeVar1 = ( nodeVar1 + ( nodeUniform1.value[ nodeUniform0.value[ ( ( instanceIndex * 2u ) + 1u ) ].x ].xyz * vec3<f32>( ( ( 1.0 - nodeUniform2.value[ instanceIndex ].zw.x ) * ( 1.0 - nodeUniform2.value[ instanceIndex ].zw.y ) ) ) ) );
		

	}


	if ( ( nodeUniform0.value[ ( ( instanceIndex * 2u ) + 1u ) ].y >= 0 ) ) {

		nodeVar1 = ( nodeVar1 + ( nodeUniform1.value[ nodeUniform0.value[ ( ( instanceIndex * 2u ) + 1u ) ].y ].xyz * vec3<f32>( ( nodeUniform2.value[ instanceIndex ].zw.x * ( 1.0 - nodeUniform2.value[ instanceIndex ].zw.y ) ) ) ) );
		

	}


	if ( ( nodeUniform0.value[ ( ( instanceIndex * 2u ) + 1u ) ].z >= 0 ) ) {

		nodeVar1 = ( nodeVar1 + ( nodeUniform1.value[ nodeUniform0.value[ ( ( instanceIndex * 2u ) + 1u ) ].z ].xyz * vec3<f32>( ( ( 1.0 - nodeUniform2.value[ instanceIndex ].zw.x ) * nodeUniform2.value[ instanceIndex ].zw.y ) ) ) );
		

	}


	if ( ( nodeUniform0.value[ ( ( instanceIndex * 2u ) + 1u ) ].w >= 0 ) ) {

		nodeVar1 = ( nodeVar1 + ( nodeUniform1.value[ nodeUniform0.value[ ( ( instanceIndex * 2u ) + 1u ) ].w ].xyz * vec3<f32>( ( nodeUniform2.value[ instanceIndex ].zw.x * nodeUniform2.value[ instanceIndex ].zw.y ) ) ) );
		

	}

	nodeUniform3.value[ instanceIndex ] = vec4<f32>( ( ( nodeVar0 - nodeVar1 ) * vec3<f32>( nodeUniform4.value[ instanceIndex ] ) ), nodeUniform4.value[ instanceIndex ] );

	

}
