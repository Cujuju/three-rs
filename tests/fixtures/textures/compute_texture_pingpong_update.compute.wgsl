// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_storage_2d<rgba16float, write>;
@binding( 1 ) @group( 0 ) var nodeUniform1 : texture_storage_2d<rgba16float, read>;

struct objectStruct {
	nodeUniform2 : u32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;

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


	// flow -> Ping-Pong Texture / Update, Ping to Pong
	if ( instanceIndex >= object.nodeUniform2 ) { return; }

	let nodeConst0 = vec2<i32>( i32( ( instanceIndex % 512u ) ), i32( ( instanceIndex / 512u ) ) );
	nodeVar0 = textureLoad( nodeUniform1, ( nodeConst0 + vec2<i32>( -1, 1 ) ) );
	nodeVar1 = textureLoad( nodeUniform1, ( nodeConst0 + vec2<i32>( -1, -1 ) ) );
	nodeVar2 = textureLoad( nodeUniform1, ( nodeConst0 + vec2<i32>( 0, 0 ) ) );
	nodeVar3 = textureLoad( nodeUniform1, ( nodeConst0 + vec2<i32>( 1, -1 ) ) );
	nodeVar4 = textureLoad( nodeUniform1, ( nodeConst0 + vec2<i32>( 1, 1 ) ) );
	textureStore( nodeUniform0, vec2<u32>( nodeConst0 ), vec4<f32>( ( ( ( ( ( ( nodeVar0 + nodeVar1 ) + nodeVar2 ) + nodeVar3 ) + nodeVar4 ) / vec4<f32>( 5.0 ) ).xyz * vec3<f32>( 1.05 ) ), 1.0 ) );

	

}
