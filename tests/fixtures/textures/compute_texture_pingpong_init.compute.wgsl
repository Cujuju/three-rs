// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_storage_2d<rgba16float, write>;

struct objectStruct {
	nodeUniform1 : vec2<f32>,
	nodeUniform2 : u32
};
@binding( 1 ) @group( 0 )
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


	// flow -> Ping-Pong Texture / Initialize
	if ( instanceIndex >= object.nodeUniform2 ) { return; }

	let nodeConst0 = ( instanceIndex % 512u );
	let nodeConst1 = ( instanceIndex / 512u );
	let nodeConst2 = vec2<f32>( ( f32( nodeConst0 ) / 512.0 ), ( f32( nodeConst1 ) / 512.0 ) );
	textureStore( nodeUniform0, vec2<u32>( nodeConst0, nodeConst1 ), vec4<f32>( ( fract( ( sin( dot( ( nodeConst2 + ( object.nodeUniform1 * vec2<f32>( 100.0 ) ) ), vec2<f32>( 12.9898, 4.1414 ) ) ) * 43758.5453 ) ) - fract( ( sin( dot( ( nodeConst2 + ( object.nodeUniform1 * vec2<f32>( 300.0 ) ) ), vec2<f32>( 12.9898, 4.1414 ) ) ) * 43758.5453 ) ) ), ( fract( ( sin( dot( ( nodeConst2 + ( object.nodeUniform1 * vec2<f32>( 200.0 ) ) ), vec2<f32>( 12.9898, 4.1414 ) ) ) * 43758.5453 ) ) - fract( ( sin( dot( ( nodeConst2 + ( object.nodeUniform1 * vec2<f32>( 300.0 ) ) ), vec2<f32>( 12.9898, 4.1414 ) ) ) * 43758.5453 ) ) ), ( fract( ( sin( dot( ( nodeConst2 + ( object.nodeUniform1 * vec2<f32>( 200.0 ) ) ), vec2<f32>( 12.9898, 4.1414 ) ) ) * 43758.5453 ) ) - fract( ( sin( dot( ( nodeConst2 + ( object.nodeUniform1 * vec2<f32>( 100.0 ) ) ), vec2<f32>( 12.9898, 4.1414 ) ) ) * 43758.5453 ) ) ), 1.0 ) );

	

}
