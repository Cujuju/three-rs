// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 3 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;

struct nodeUniform0Struct {
	value : array< vec3<f32> >
};
@binding( 0 ) @group( 1 )
var<storage, read_write> nodeUniform0 : nodeUniform0Struct;

struct nodeUniform1Struct {
	value : array< vec3<f32> >
};
@binding( 1 ) @group( 1 )
var<storage, read_write> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform2Struct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 1 )
var<storage, read_write> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform5Struct {
	value : array< vec3<f32> >
};
@binding( 4 ) @group( 1 )
var<storage, read_write> nodeUniform5 : nodeUniform5Struct;

struct renderStruct {
	nodeUniform6 : f32,
	nodeUniform3 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform7 : u32
};
@binding( 5 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec2<u32>;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : vec4<f32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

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


	// flow -> Rain / Update Particles
	if ( instanceIndex >= object.nodeUniform7 ) { return; }

	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + nodeUniform1.value[ instanceIndex ] );
	nodeUniform2.value[ instanceIndex ].x = ( nodeUniform2.value[ instanceIndex ].x + ( render.nodeUniform3 * 4.0 ) );
	nodeVar1 = textureDimensions( nodeUniform4, u32( 0 ) );
	nodeVar0 = textureLoad( nodeUniform4, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( ( ( nodeUniform0.value[ instanceIndex ].xz + vec2<f32>( 50.0 ) ) / vec2<f32>( 100.0 ) ) ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst0 = ( nodeVar0.y + 0.05 );

	if ( ( ( nodeUniform0.value[ instanceIndex ].y + -0.9 ) < nodeConst0 ) ) {

		nodeUniform0.value[ instanceIndex ].y = 25.0;
		nodeVar2 = nodeUniform0.value[ instanceIndex ].xz;
		nodeUniform5.value[ instanceIndex ].x = nodeVar2[ 0 ];
		nodeUniform5.value[ instanceIndex ].z = nodeVar2[ 1 ];
		nodeUniform5.value[ instanceIndex ].y = nodeConst0;
		nodeUniform2.value[ instanceIndex ].x = 1.0;
		nodeUniform0.value[ instanceIndex ].x = ( ( fn5( u32( ( f32( instanceIndex ) + render.nodeUniform6 ) ) ) * 100.0 ) + -50.0 );
		nodeUniform0.value[ instanceIndex ].z = ( ( fn5( u32( ( f32( instanceIndex ) + ( render.nodeUniform6 + 1698950.0 ) ) ) ) * 100.0 ) + -50.0 );
		

	}

	nodeVar3 = textureLoad( nodeUniform4, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( ( ( nodeUniform5.value[ instanceIndex ].xz + vec2<f32>( 50.0 ) ) / vec2<f32>( 100.0 ) ) ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );

	if ( ( nodeUniform5.value[ instanceIndex ].y > ( nodeVar3.y + 0.05 ) ) ) {

		nodeUniform2.value[ instanceIndex ].x = 1000.0;
		

	}


	

}
