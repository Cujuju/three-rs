// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform0Struct {
	value : array< vec4<f32> >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> nodeUniform0 : nodeUniform0Struct;

struct objectStruct {
	nodeUniform1 : i32,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : mat3x3<f32>,
	nodeUniform5 : u32
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// vars


// codes
fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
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


	// flow -> type_promotion
	if ( instanceIndex >= object.nodeUniform5 ) { return; }

	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( instanceIndex * 2u ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( instanceIndex * 2u ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( f32( instanceIndex ) * 2.7 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( i32( instanceIndex ) - -1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( f32( object.nodeUniform1 ) + 3000000000.0 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( object.nodeUniform1 + i32( instanceIndex ) ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( f32( object.nodeUniform1 ) * object.nodeUniform2 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( object.nodeUniform2 * f32( object.nodeUniform1 ) ) ) );
	let nodeConst0 = vec3<i32>( object.nodeUniform1, i32( 2.0 ), i32( 3.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( vec3<f32>( nodeConst0 ) * vec3<f32>( object.nodeUniform2 ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( object.nodeUniform3 * vec3<f32>( f32( object.nodeUniform1 ) ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( object.nodeUniform3 + vec3<f32>( nodeConst0 ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( instanceIndex % 4u ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( object.nodeUniform1 % i32( instanceIndex ) ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( tsl_mod_float( f32( object.nodeUniform1 ), object.nodeUniform2 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( tsl_mod_vec3( object.nodeUniform3, vec3<f32>( 2.0 ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( instanceIndex << u32( object.nodeUniform1 ) ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( object.nodeUniform1 >> 2u ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( object.nodeUniform1 & 7 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( instanceIndex ^ u32( object.nodeUniform1 ) ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( ~ object.nodeUniform1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( ( f32( object.nodeUniform1 ) * object.nodeUniform4 ) * object.nodeUniform3 ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( f32( object.nodeUniform1 ) * object.nodeUniform4 * object.nodeUniform3 ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( object.nodeUniform4 * object.nodeUniform3 ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( object.nodeUniform3 * object.nodeUniform4 ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( instanceIndex < 4u ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( object.nodeUniform1 > i32( instanceIndex ) ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( f32( instanceIndex ) == object.nodeUniform2 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( ( instanceIndex > 0u ) && ( object.nodeUniform1 < 2 ) ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( 1u - instanceIndex ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( - object.nodeUniform1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( ( ! bool( object.nodeUniform1 ) ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( max( f32( object.nodeUniform1 ), object.nodeUniform2 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( min( i32( instanceIndex ), object.nodeUniform1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( max( instanceIndex, 1u ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( clamp( object.nodeUniform1, 0, 10 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( clamp( object.nodeUniform1, 0, 1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( clamp( object.nodeUniform3, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( abs( object.nodeUniform1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( sin( f32( object.nodeUniform1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( floor( vec3<f32>( nodeConst0 ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( sqrt( f32( instanceIndex ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( pow( f32( instanceIndex ), 2.0 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( pow( object.nodeUniform2, f32( object.nodeUniform1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( mix( f32( instanceIndex ), f32( object.nodeUniform1 ), 0.5 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( mix( object.nodeUniform3, vec3<f32>( 1.0, 1.0, 1.0 ), f32( object.nodeUniform1 ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( step( f32( object.nodeUniform1 ), f32( instanceIndex ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( smoothstep( 0.0, 10.0, f32( object.nodeUniform1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( dot( vec3<f32>( nodeConst0 ), object.nodeUniform3 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( cross( vec3<f32>( nodeConst0 ), object.nodeUniform3 ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( ( 1.0 / f32( object.nodeUniform1 ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( abs( ( object.nodeUniform1 - i32( instanceIndex ) ) ) ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( vec3<f32>( max( nodeConst0, vec3<i32>( i32( 2.0 ) ) ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( refract( object.nodeUniform3, object.nodeUniform3, f32( object.nodeUniform1 ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( 2 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( -2 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( 0u ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( 2u ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( vec3<f32>( vec2<f32>( vec2<i32>( 1, 2 ) ), 0.0 ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( vec3<f32>( f32( object.nodeUniform1 ), 1.0, 2.0 ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( vec3<f32>( vec3<i32>( i32( object.nodeUniform2 ), i32( 1.0 ), i32( 2.0 ) ) ), 1.0 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( object.nodeUniform2 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( object.nodeUniform2 ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( f32( object.nodeUniform1 ) ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( vec3<f32>( object.nodeUniform2 ).x ) );
	nodeUniform0.value[ instanceIndex ] = ( nodeUniform0.value[ instanceIndex ] + vec4<f32>( vec3<f32>( vec3<f32>( object.nodeUniform2 ).yz, 0.0 ), 1.0 ) );

	

}
