// Three.js r188 - Node System

// directives


// structs


// uniforms

struct renderStruct {
	nodeUniform7 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform5 : f32,
	nodeUniform6 : f32,
	nodeUniform10 : mat4x4<f32>,
	nodeUniform12 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) @interpolate(flat, either) nodeVarying3 : u32,
	@location( 1 ) nodeVarying4 : vec4<f32>,
	@location( 2 ) nodeVarying5 : vec2<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec4<f32>;

// codes


@vertex
fn main( @builtin( instance_index ) instanceIndex : u32,
	@location( 0 ) position : vec3<f32>,
	@location( 1 ) uv : vec2<f32>,
	@location( 2 ) nodeAttribute0 : vec4<f32>,
	@location( 3 ) nodeAttribute1 : vec4<f32>,
	@location( 4 ) nodeAttribute2 : vec4<f32>,
	@location( 5 ) nodeAttribute3 : vec4<f32>,
	@location( 6 ) nodeAttribute4 : vec4<f32>,
	@location( 7 ) nodeAttribute11 : vec4<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	positionLocal = ( mat4x4<f32>( nodeAttribute0, nodeAttribute1, nodeAttribute2, nodeAttribute3 ) * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	positionLocal = nodeAttribute4.xyz;
	varyings.nodeVarying3 = instanceIndex;
	varyings.nodeVarying4 = nodeAttribute4;
	varyings.nodeVarying5 = uv;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform10 );
	let nodeConst0 = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) );
	let nodeConst1 = atan2( nodeAttribute11.y, nodeAttribute11.x );
	let nodeConst2 = cos( nodeConst1 );
	let nodeConst3 = sin( nodeConst1 );
	v_positionView = vec4<f32>( ( nodeConst0.xy + ( mat2x2<f32>( nodeConst2, nodeConst3, ( - nodeConst3 ), nodeConst2 ) * ( position.xy * ( vec2<f32>( length( object.nodeUniform10[ 0u ].xyz ), length( object.nodeUniform10[ 1u ].xyz ) ) * vec2<f32>( object.nodeUniform12 ) ) ) ) ), nodeConst0.zw );
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * v_positionView );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
