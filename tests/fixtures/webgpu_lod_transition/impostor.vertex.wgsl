// Three.js r188 - Node System

// directives


// structs


// uniforms

struct nodeUniform5Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 11 ) @group( 1 )
var<uniform> nodeUniform5 : nodeUniform5Struct;

struct nodeUniform6Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 12 ) @group( 1 )
var<uniform> nodeUniform6 : nodeUniform6Struct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform32 : vec3<f32>,
	nodeUniform30 : vec3<f32>,
	nodeUniform31 : vec3<f32>,
	cameraWorldMatrix : mat4x4<f32>,
	nodeUniform33 : mat4x4<f32>,
	nodeUniform34 : f32,
	nodeUniform35 : f32,
	nodeUniform37 : f32,
	nodeUniform38 : vec2<f32>,
	nodeUniform39 : f32,
	nodeUniform40 : vec3<f32>,
	nodeUniform41 : f32,
	nodeUniform42 : f32,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform7 : f32,
	lodTransition : f32,
	nodeUniform12 : vec2<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : mat3x3<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform20 : f32,
	nodeUniform23 : mat3x3<f32>,
	nodeUniform25 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@location( 3 ) v_normalViewGeometry : vec3<f32>,
	@location( 4 ) vImpostorTile : vec4<f32>,
	@location( 5 ) vImpostorUv : vec2<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> normalLocal : vec3<f32>;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes
fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }


@vertex
fn main( @builtin( vertex_index ) vertexIndex : u32,
	@location( 0 ) position : vec3<f32>,
	@location( 1 ) normal : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	let nodeConst0 = ( render.cameraProjectionMatrix[ 3u ].w < 0.5 );

	if ( nodeConst0 ) {

		nodeVar0 = ( ( object.nodeUniform1 * vec4<f32>( render.cameraPosition, 1.0 ) ).xyz - object.nodeUniform3 );

	} else {

		nodeVar0 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( render.cameraViewMatrix[ 0u ].z, render.cameraViewMatrix[ 1u ].z, render.cameraViewMatrix[ 2u ].z ), 0.0 ) ).xyz;

	}

	nodeVar1 = max( length( nodeVar0.xz ), 0.000001 );
	nodeVar2 = ( ( atan2( nodeVar0.x, nodeVar0.z ) * 1.2732395447351628 ) + 8.0 );
	nodeVar3 = clamp( ( ( atan2( nodeVar0.y, nodeVar1 ) - 0.0 ) * 2.5 ), 0.0, 2.0 );
	let nodeConst1 = i32( floor( nodeVar3 ) );
	let nodeConst2 = ( ( object.nodeUniform3.y * nodeVar1 ) / max( length( nodeVar0 ), 0.000001 ) );
	let nodeConst3 = ( nodeUniform5.value[ nodeConst1 ].x - nodeConst2 );
	let nodeConst4 = min( ( nodeConst1 + 1 ), 2 );
	let nodeConst5 = ( nodeUniform5.value[ nodeConst4 ].x - nodeConst2 );
	let nodeConst6 = ( vertexIndex % 6u );

	if ( ( ( ( nodeConst6 == 2u ) || ( nodeConst6 == 4u ) ) || ( nodeConst6 == 5u ) ) ) {

		nodeVar4 = 1.0;

	} else {

		nodeVar4 = 0.0;

	}

	let nodeConst7 = mix( min( ( nodeConst3 - nodeUniform6.value[ nodeConst1 ].x ), ( nodeConst5 - nodeUniform6.value[ nodeConst4 ].x ) ), max( ( nodeConst3 + nodeUniform6.value[ nodeConst1 ].x ), ( nodeConst5 + nodeUniform6.value[ nodeConst4 ].x ) ), nodeVar4 );
	varyings.vImpostorTile = vec4<f32>( tsl_mod_float( floor( nodeVar2 ), 8.0 ), fract( nodeVar2 ), nodeVar3, ( nodeConst7 + nodeConst2 ) );

	if ( ( ( ( nodeConst6 == 1u ) || ( nodeConst6 == 2u ) ) || ( nodeConst6 == 4u ) ) ) {

		nodeVar5 = 1.0;

	} else {

		nodeVar5 = -1.0;

	}

	varyings.vImpostorUv = vec2<f32>( ( ( nodeVar5 * 0.5 ) + 0.5 ), nodeVar4 );
	let nodeConst8 = ( vec3<f32>( nodeVar0.z, 0.0, ( - nodeVar0.x ) ) / vec3<f32>( nodeVar1 ) );
	let nodeConst9 = normalize( nodeVar0 );
	nodeVar6 = ( ( object.nodeUniform3 + ( nodeConst8 * vec3<f32>( ( nodeVar5 * object.nodeUniform7 ) ) ) ) + ( cross( nodeConst9, nodeConst8 ) * vec3<f32>( nodeConst7 ) ) );

	if ( nodeConst0 ) {

		let nodeConst10 = ( object.nodeUniform3 + nodeVar0 );
		nodeVar7 = ( nodeConst10 + ( ( nodeVar6 - nodeConst10 ) * vec3<f32>( max( ( 1.0 - ( object.nodeUniform7 / max( length( nodeVar0 ), 0.000001 ) ) ), 0.5 ) ) ) );

	} else {

		nodeVar7 = ( nodeVar6 - ( nodeConst9 * vec3<f32>( ( object.nodeUniform7 * smoothstep( 0.0, ( object.nodeUniform3.y * 1.2 ), nodeVar6.y ) ) ) ) );

	}

	nodeVar8 = nodeVar7;
	normalLocal = normal;
	normalLocal = nodeConst9;
	positionLocal = nodeVar8;
	varyings.v_normalViewGeometry = normalize( ( render.cameraViewMatrix * vec4<f32>( ( object.nodeUniform18 * normalLocal ), 0.0 ) ).xyz );
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform25 );
	varyings.v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	varyings.v_positionViewDirection = ( - varyings.v_positionView );
	varyings.v_positionWorld = ( object.nodeUniform25 * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( varyings.v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
