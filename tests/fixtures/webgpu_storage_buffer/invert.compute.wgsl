// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform0Struct {
	value : array< f32 >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> nodeUniform0 : nodeUniform0Struct;

struct nodeUniform1Struct {
	value : array< vec2<f32> >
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

// vars


// codes


@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32>,
	@builtin( subgroup_size ) subgroupSize : u32 ) {

	// local vars
	
	var nodeVar0 : f32;
	var nodeVar1 : vec2<f32>;
	var nodeVar2 : vec3<f32>;
	var nodeVar3 : vec4<f32>;


	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Buffer Order / Reverse
	nodeVar0 = nodeUniform0.value[ ( 31u - instanceIndex ) ];
	workgroupBarrier();
	nodeUniform0.value[ instanceIndex ] = nodeVar0;
	nodeVar1 = nodeUniform1.value[ ( 31u - instanceIndex ) ];
	workgroupBarrier();
	nodeUniform1.value[ instanceIndex ] = nodeVar1;
	nodeVar2 = nodeUniform2.value[ ( 31u - instanceIndex ) ];
	workgroupBarrier();
	nodeUniform2.value[ instanceIndex ] = nodeVar2;
	nodeVar3 = nodeUniform3.value[ ( 31u - instanceIndex ) ];
	workgroupBarrier();
	nodeUniform3.value[ instanceIndex ] = nodeVar3;

	

}
