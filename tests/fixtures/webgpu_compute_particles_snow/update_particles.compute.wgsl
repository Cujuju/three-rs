// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 1 ) @group( 1 ) var nodeUniform1 : texture_2d<f32>;

struct nodeUniform0Struct {
	value : array< vec3<f32> >
};
@binding( 0 ) @group( 1 )
var<storage, read_write> nodeUniform0 : nodeUniform0Struct;

struct nodeUniform2Struct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 1 )
var<storage, read_write> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform3Struct {
	value : array< vec4<f32> >
};
@binding( 3 ) @group( 1 )
var<storage, read_write> nodeUniform3 : nodeUniform3Struct;

struct nodeUniform5Struct {
	value : array< vec3<f32> >
};
@binding( 4 ) @group( 1 )
var<storage, read_write> nodeUniform5 : nodeUniform5Struct;

struct renderStruct {
	nodeUniform4 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform6 : u32
};
@binding( 5 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec2<u32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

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


	// flow -> Update Particles
	if ( instanceIndex >= object.nodeUniform6 ) { return; }

	nodeVar1 = textureDimensions( nodeUniform1, u32( 0 ) );
	nodeVar0 = textureLoad( nodeUniform1, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( ( ( nodeUniform0.value[ instanceIndex ].xz + vec2<f32>( 50.0 ) ) / vec2<f32>( 100.0 ) ) ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).x;

	if ( ( nodeUniform0.value[ instanceIndex ].y > ( nodeVar0 + ( nodeUniform2.value[ instanceIndex ].x * 0.2 ) ) ) ) {

		nodeUniform0.value[ instanceIndex ].x = ( nodeUniform3.value[ instanceIndex ].x + ( sin( ( ( render.nodeUniform4 * ( nodeUniform3.value[ instanceIndex ].w * nodeUniform3.value[ instanceIndex ].w ) ) * 0.4 ) ) * 3.0 ) );
		nodeUniform0.value[ instanceIndex ].z = ( nodeUniform3.value[ instanceIndex ].z + ( cos( ( ( render.nodeUniform4 * nodeUniform3.value[ instanceIndex ].w ) * 0.4 ) ) * ( nodeUniform3.value[ instanceIndex ].w * 10.0 ) ) );
		nodeUniform0.value[ instanceIndex ].y = ( nodeUniform0.value[ instanceIndex ].y + nodeUniform3.value[ instanceIndex ].y );
		

	} else {

		nodeUniform5.value[ instanceIndex ] = nodeUniform0.value[ instanceIndex ];
		

	}


	

}
