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
	nodeUniform4 : mat4x4<f32>,
	nodeUniform5 : f32,
	nodeUniform6 : vec2<f32>,
	nodeUniform7 : f32
};
@binding( 1 ) @group( 1 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying3 : vec2<f32>,
	@location( 1 ) @interpolate(flat, either) nodeVarying4 : u32,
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
	@location( 2 ) nodeAttribute0 : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	positionLocal = nodeAttribute0;
	varyings.nodeVarying3 = uv;
	varyings.nodeVarying4 = instanceIndex;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform4 );
	let nodeConst2 = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) );
	let nodeConst3 = object.nodeUniform5;
	let nodeConst4 = cos( nodeConst3 );
	let nodeConst5 = sin( nodeConst3 );
	v_positionView = vec4<f32>( ( nodeConst2.xy + ( mat2x2<f32>( nodeConst4, nodeConst5, ( - nodeConst5 ), nodeConst4 ) * ( ( position.xy - ( object.nodeUniform6 - vec2<f32>( 0.5 ) ) ) * ( vec2<f32>( length( object.nodeUniform4[ 0u ].xyz ), length( object.nodeUniform4[ 1u ].xyz ) ) * vec2<f32>( object.nodeUniform7 ) ) ) ) ), nodeConst2.zw );
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * v_positionView );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
