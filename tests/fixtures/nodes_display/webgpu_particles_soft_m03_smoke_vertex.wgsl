// Three.js r188 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform0 : u32,
	nodeUniform4 : u32,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : f32,
	nodeUniform8 : vec2<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform12 : vec2<f32>,
	cameraNear : f32,
	cameraFar : f32,
	nodeUniform1 : f32,
	nodeUniform3 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) positionLocal : vec3<f32>,
	@location( 1 ) v_positionView : vec4<f32>,
	@location( 2 ) nodeVarying3 : vec2<f32>,
	@location( 3 ) @interpolate(flat, either) nodeVarying4 : u32,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> modelViewMatrix : mat4x4<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}


fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }


@vertex
fn main( @builtin( instance_index ) instanceIndex : u32,
	@location( 0 ) position : vec3<f32>,
	@location( 1 ) uv : vec2<f32> ) -> VaryingsStruct {

	// flow
	// code

	varyings.positionLocal = position;
	let nodeConst0 = ( ( instanceIndex * 4u ) + ( object.nodeUniform0 ^ 2246822507u ) );
	let nodeConst1 = ( ( instanceIndex * 4u ) + ( object.nodeUniform0 ^ 0u ) );
	let nodeConst2 = tsl_mod_float( ( ( ( render.nodeUniform1 + 20.0 ) * 0.2 ) * mix( vec4<f32>( 0.1, 0.1, 0.1, 0.1 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst1 ), fn5( ( nodeConst1 + 1u ) ), fn5( ( nodeConst1 + 2u ) ), fn5( ( nodeConst1 + 3u ) ) ) ).x ), 1.0 );
	varyings.positionLocal = ( mix( vec4<f32>( -2.0, 0.0, -2.0, 0.0 ), vec4<f32>( 2.0, 7.0, 2.0, 0.0 ), vec4<f32>( fn5( nodeConst0 ), fn5( ( nodeConst0 + 1u ) ), fn5( ( nodeConst0 + 2u ) ), fn5( ( nodeConst0 + 3u ) ) ) ).xyz * vec3<f32>( nodeConst2 ) );
	varyings.nodeVarying3 = uv;
	varyings.nodeVarying4 = instanceIndex;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform6 );
	let nodeConst8 = ( modelViewMatrix * vec4<f32>( varyings.positionLocal, 1.0 ) );
	let nodeConst9 = object.nodeUniform7;
	let nodeConst10 = cos( nodeConst9 );
	let nodeConst11 = sin( nodeConst9 );
	let nodeConst12 = ( ( instanceIndex * 4u ) + ( object.nodeUniform0 ^ 198677718u ) );
	varyings.v_positionView = vec4<f32>( ( nodeConst8.xy + ( mat2x2<f32>( nodeConst10, nodeConst11, ( - nodeConst11 ), nodeConst10 ) * ( ( position.xy - ( object.nodeUniform8 - vec2<f32>( 0.5 ) ) ) * ( vec2<f32>( length( object.nodeUniform6[ 0u ].xyz ), length( object.nodeUniform6[ 1u ].xyz ) ) * vec2<f32>( ( mix( vec4<f32>( 6.0, 6.0, 6.0, 6.0 ), vec4<f32>( 8.0, 8.0, 8.0, 8.0 ), vec4<f32>( fn5( nodeConst12 ), fn5( ( nodeConst12 + 1u ) ), fn5( ( nodeConst12 + 2u ) ), fn5( ( nodeConst12 + 3u ) ) ) ).x * max( nodeConst2, 0.3 ) ) ) ) ) ) ), nodeConst8.zw );
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * varyings.v_positionView );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
