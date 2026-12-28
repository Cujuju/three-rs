// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform4Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 1 ) @group( 0 )
var<uniform> nodeUniform4 : nodeUniform4Struct;

struct nodeUniform5Struct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> nodeUniform5 : nodeUniform5Struct;

struct nodeUniform6Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 3 ) @group( 0 )
var<uniform> nodeUniform6 : nodeUniform6Struct;

struct nodeUniform8Struct {
	value : array< vec3<f32> >
};
@binding( 4 ) @group( 0 )
var<storage, read_write> nodeUniform8 : nodeUniform8Struct;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : f32,
	nodeUniform2 : u32,
	nodeUniform3 : f32,
	nodeUniform7 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;

// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}


fn tsl_mod_vec3( x : vec3f, y : vec3f ) -> vec3f { return x - y * floor( x / y ); }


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


	// flow -> Attractor Particles / Update
	if ( instanceIndex >= object.nodeUniform12 ) { return; }

	nodeVar0 = ( 0.016666666666666666 * object.nodeUniform0 );
	nodeVar1 = vec3<f32>( 0.0, 0.0, 0.0 );
	var nodeVar2 : f32 = ( ( ( ( fn5( ( instanceIndex + 2952395u ) ) - 0.25 ) / ( 1.0 - 0.25 ) ) * ( 1.0 - 0.0 ) ) + 0.0 );
	nodeVar3 = nodeVar2;
	nodeVar4 = ( nodeVar3 * object.nodeUniform1 );

	for ( var i : i32 = 0; i < i32( object.nodeUniform2 ); i ++ ) {

		let nodeConst0 = ( nodeUniform4.value[ i ].xyz - nodeUniform5.value[ instanceIndex ] );
		nodeVar5 = ( ( ( object.nodeUniform3 * nodeVar4 ) * 6.67e-11 ) / pow( length( nodeConst0 ), 2.0 ) );
		nodeVar1 = ( nodeVar1 + ( normalize( nodeConst0 ) * vec3<f32>( nodeVar5 ) ) );
		nodeVar1 = ( nodeVar1 + cross( ( ( nodeUniform6.value[ i ].xyz * vec3<f32>( nodeVar5 ) ) * vec3<f32>( object.nodeUniform7 ) ), nodeConst0 ) );

	}

	nodeUniform8.value[ instanceIndex ] = ( nodeUniform8.value[ instanceIndex ] + ( nodeVar1 * vec3<f32>( nodeVar0 ) ) );

	if ( ( length( nodeUniform8.value[ instanceIndex ] ) > object.nodeUniform9 ) ) {

		nodeUniform8.value[ instanceIndex ] = ( normalize( nodeUniform8.value[ instanceIndex ] ) * vec3<f32>( object.nodeUniform9 ) );
		

	}

	nodeUniform8.value[ instanceIndex ] = ( nodeUniform8.value[ instanceIndex ] * vec3<f32>( ( 1.0 - object.nodeUniform10 ) ) );
	nodeUniform5.value[ instanceIndex ] = ( nodeUniform5.value[ instanceIndex ] + ( nodeUniform8.value[ instanceIndex ] * vec3<f32>( nodeVar0 ) ) );
	nodeVar6 = ( object.nodeUniform11 / 2.0 );
	nodeUniform5.value[ instanceIndex ] = ( tsl_mod_vec3( ( nodeUniform5.value[ instanceIndex ] + vec3<f32>( nodeVar6 ) ), vec3<f32>( object.nodeUniform11 ) ) - vec3<f32>( nodeVar6 ) );

	

}
