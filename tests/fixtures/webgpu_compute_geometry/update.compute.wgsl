// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform1Struct {
	value : array< vec3<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform5Struct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> nodeUniform5 : nodeUniform5Struct;

struct nodeUniform7Struct {
	value : array< vec3<f32> >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> nodeUniform7 : nodeUniform7Struct;

struct objectStruct {
	nodeUniform0 : vec4<f32>,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform6 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : u32
};
@binding( 0 ) @group( 0 )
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


	// flow -> Jelly / Update
	if ( instanceIndex >= object.nodeUniform9 ) { return; }


	if ( ( object.nodeUniform0.w == 1.0 ) ) {

		let nodeConst0 = ( object.nodeUniform2 * vec4<f32>( nodeUniform1.value[ instanceIndex ], 1.0 ) );
		nodeUniform1.value[ instanceIndex ] = ( vec4<f32>( nodeUniform1.value[ instanceIndex ], 1.0 ) + ( normalize( ( vec4<f32>( object.nodeUniform0.xyz, 1.0 ) - nodeConst0 ) ) * vec4<f32>( ( max( ( object.nodeUniform3 - distance( nodeConst0, vec4<f32>( object.nodeUniform0.xyz, 1.0 ) ) ), 0.0 ) * object.nodeUniform4 ) ) ) ).xyz;
		

	}

	nodeUniform5.value[ instanceIndex ] = ( nodeUniform5.value[ instanceIndex ] + ( vec3<f32>( ( object.nodeUniform6 * distance( nodeUniform7.value[ instanceIndex ], nodeUniform1.value[ instanceIndex ] ) ) ) * ( nodeUniform7.value[ instanceIndex ] - nodeUniform1.value[ instanceIndex ] ) ) );
	nodeUniform5.value[ instanceIndex ] = ( nodeUniform5.value[ instanceIndex ] * vec3<f32>( object.nodeUniform8 ) );
	nodeUniform1.value[ instanceIndex ] = ( nodeUniform1.value[ instanceIndex ] + nodeUniform5.value[ instanceIndex ] );

	

}
