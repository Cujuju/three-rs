// Three.js r187dev - Node System

// directives


// structs


// uniforms

struct renderStruct {
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform8 : vec4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform5 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> modelViewMatrix : mat4x4<f32>;
var<private> v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec3<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes


@vertex
fn main( @location( 0 ) position : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform4 );
	positionLocal = position;
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	let VERTEX_nodeConst1 = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );
	VERTEX_v_modelViewProjection = VERTEX_nodeConst1;
	let nodeConst2 = 0.5;
	let nodeConst3 = cos( nodeConst2 );
	let nodeConst4 = sin( nodeConst2 );
	let VERTEX_nodeConst5 = ( VERTEX_v_modelViewProjection + vec4<f32>( ( ( ( ( mat2x2<f32>( nodeConst3, nodeConst4, ( - nodeConst4 ), nodeConst3 ) * position.xy ) * ( vec2<f32>( ( ( object.nodeUniform5 * render.nodeUniform6 ) * ( render.nodeUniform7 / ( - v_positionView.z ) ) ) ) * vec2<f32>( 2.0, 3.0 ) ) ) / ( render.nodeUniform8.zw / vec2<f32>( 2.0 ) ) ) * vec2<f32>( VERTEX_v_modelViewProjection.w ) ), 0.0, 0.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_nodeConst5;

	return varyings;

}
