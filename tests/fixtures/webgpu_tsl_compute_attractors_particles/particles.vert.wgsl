// Three.js r188 - Node System

// directives


// structs


// uniforms

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform12 : mat4x4<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying3 : vec3<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> modelViewMatrix : mat4x4<f32>;
var<private> nodeVar0 : f32;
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
	@location( 1 ) nodeAttribute0 : vec4<f32>,
	@location( 2 ) nodeAttribute1 : vec4<f32>,
	@location( 3 ) nodeAttribute2 : vec4<f32>,
	@location( 4 ) nodeAttribute3 : vec4<f32>,
	@location( 5 ) nodeAttribute4 : vec3<f32>,
	@location( 6 ) nodeAttribute7 : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	positionLocal = ( mat4x4<f32>( nodeAttribute0, nodeAttribute1, nodeAttribute2, nodeAttribute3 ) * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	positionLocal = nodeAttribute4;
	varyings.nodeVarying3 = nodeAttribute7;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform12 );
	let nodeConst0 = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) );
	let nodeConst1 = object.nodeUniform13;
	let nodeConst2 = cos( nodeConst1 );
	let nodeConst3 = sin( nodeConst1 );
	nodeVar0 = ( ( ( ( fn5( ( instanceIndex + 2952395u ) ) - 0.25 ) / ( 1.0 - 0.25 ) ) * ( 1.0 - 0.0 ) ) + 0.0 );
	v_positionView = vec4<f32>( ( nodeConst0.xy + ( mat2x2<f32>( nodeConst2, nodeConst3, ( - nodeConst3 ), nodeConst2 ) * ( position.xy * ( vec2<f32>( length( object.nodeUniform12[ 0u ].xyz ), length( object.nodeUniform12[ 1u ].xyz ) ) * vec2<f32>( ( nodeVar0 * object.nodeUniform14 ) ) ) ) ) ), nodeConst0.zw );
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * v_positionView );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
