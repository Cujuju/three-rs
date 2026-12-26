// Three.js r188 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform4 : u32,
	nodeUniform6 : vec3<f32>,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : u32,
	nodeUniform9 : f32,
	nodeUniform12 : mat4x4<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform5 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) @interpolate(flat, either) nodeVarying3 : u32,
	@location( 1 ) nodeVarying4 : vec2<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : f32;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec4<f32>;

// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}




@vertex
fn main( @builtin( instance_index ) instanceIndex : u32,
	@location( 0 ) position : vec3<f32>,
	@location( 1 ) uv : vec2<f32>,
	@location( 2 ) nodeAttribute0 : vec4<f32>,
	@location( 3 ) nodeAttribute1 : vec4<f32>,
	@location( 4 ) nodeAttribute2 : vec4<f32>,
	@location( 5 ) nodeAttribute3 : vec4<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	positionLocal = ( mat4x4<f32>( nodeAttribute0, nodeAttribute1, nodeAttribute2, nodeAttribute3 ) * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	let nodeConst0 = ( ( instanceIndex * 4u ) + ( object.nodeUniform4 ^ 198677718u ) );
	let nodeConst1 = ( ( instanceIndex * 4u ) + ( object.nodeUniform4 ^ 2246822507u ) );
	let nodeConst2 = ( ( floor( mix( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 3.0, 3.0, 3.0, 3.0 ), vec4<f32>( fn5( nodeConst0 ), fn5( ( nodeConst0 + 1u ) ), fn5( ( nodeConst0 + 2u ) ), fn5( ( nodeConst0 + 3u ) ) ) ).x ) * ( 6.283185307179586 / 3.0 ) ) + ( render.nodeUniform5 * ( 1.0 - mix( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst1 ), fn5( ( nodeConst1 + 1u ) ), fn5( ( nodeConst1 + 2u ) ), fn5( ( nodeConst1 + 3u ) ) ) ).x ) ) );
	nodeVar0 = ( pow( mix( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst1 ), fn5( ( nodeConst1 + 1u ) ), fn5( ( nodeConst1 + 2u ) ), fn5( ( nodeConst1 + 3u ) ) ) ).x, 1.5 ) * 5.0 );
	let nodeConst3 = ( ( instanceIndex * 4u ) + ( object.nodeUniform4 ^ 2445500225u ) );
	positionLocal = ( ( vec3<f32>( cos( nodeConst2 ), 0.0, sin( nodeConst2 ) ) * vec3<f32>( nodeVar0 ) ) + ( ( ( ( mix( vec4<f32>( -1.0, -1.0, -1.0, 0.0 ), vec4<f32>( 1.0, 1.0, 1.0, 0.0 ), vec4<f32>( fn5( nodeConst3 ), fn5( ( nodeConst3 + 1u ) ), fn5( ( nodeConst3 + 2u ) ), fn5( ( nodeConst3 + 3u ) ) ) ).xyz * mix( vec4<f32>( -1.0, -1.0, -1.0, 0.0 ), vec4<f32>( 1.0, 1.0, 1.0, 0.0 ), vec4<f32>( fn5( nodeConst3 ), fn5( ( nodeConst3 + 1u ) ), fn5( ( nodeConst3 + 2u ) ), fn5( ( nodeConst3 + 3u ) ) ) ).xyz ) * mix( vec4<f32>( -1.0, -1.0, -1.0, 0.0 ), vec4<f32>( 1.0, 1.0, 1.0, 0.0 ), vec4<f32>( fn5( nodeConst3 ), fn5( ( nodeConst3 + 1u ) ), fn5( ( nodeConst3 + 2u ) ), fn5( ( nodeConst3 + 3u ) ) ) ).xyz ) * vec3<f32>( mix( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst1 ), fn5( ( nodeConst1 + 1u ) ), fn5( ( nodeConst1 + 2u ) ), fn5( ( nodeConst1 + 3u ) ) ) ).x ) ) + vec3<f32>( 0.2 ) ) );
	varyings.nodeVarying3 = instanceIndex;
	varyings.nodeVarying4 = uv;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform12 );
	let nodeConst5 = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) );
	let nodeConst6 = object.nodeUniform13;
	let nodeConst7 = cos( nodeConst6 );
	let nodeConst8 = sin( nodeConst6 );
	let nodeConst9 = ( ( instanceIndex * 4u ) + ( object.nodeUniform4 ^ 0u ) );
	v_positionView = vec4<f32>( ( nodeConst5.xy + ( mat2x2<f32>( nodeConst7, nodeConst8, ( - nodeConst8 ), nodeConst7 ) * ( position.xy * ( vec2<f32>( length( object.nodeUniform12[ 0u ].xyz ), length( object.nodeUniform12[ 1u ].xyz ) ) * vec2<f32>( ( mix( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst9 ), fn5( ( nodeConst9 + 1u ) ), fn5( ( nodeConst9 + 2u ) ), fn5( ( nodeConst9 + 3u ) ) ) ).x * object.nodeUniform14 ) ) ) ) ) ), nodeConst5.zw );
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * v_positionView );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
