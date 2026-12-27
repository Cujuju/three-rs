// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;

struct nodeUniform1Struct {
	value : array< u32 >
};
@binding( 2 ) @group( 0 )
var<storage, read> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform2Struct {
	value : array< vec4<f32> >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform3Struct {
	value : array< vec4<f32> >
};
@binding( 4 ) @group( 0 )
var<storage, read_write> nodeUniform3 : nodeUniform3Struct;

struct objectStruct {
	nodeUniform4 : u32
};
@binding( 5 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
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


	// flow -> Seam Stitch / Initialize
	if ( instanceIndex >= object.nodeUniform4 ) { return; }

	nodeVar0 = textureLoad( nodeUniform0, vec2<i32>( i32( ( nodeUniform1.value[ instanceIndex ] % 200u ) ), i32( ( nodeUniform1.value[ instanceIndex ] / 200u ) ) ), u32( 0u ) );
	nodeVar1 = nodeVar0;

	if ( ( nodeVar1.w > 0.0 ) ) {

		nodeVar2 = 0.02;

	} else {

		nodeVar2 = 0.002;

	}

	nodeUniform2.value[ instanceIndex ] = vec4<f32>( nodeVar1.xyz, nodeVar2 );
	nodeUniform3.value[ instanceIndex ] = vec4<f32>( nodeVar1.xyz, nodeVar2 );

	

}
