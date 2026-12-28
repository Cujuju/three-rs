// Three.js r188 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform4 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform11 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform3 : f32,
	nodeUniform5 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying3 : vec2<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec3<f32>;

// codes


@vertex
fn main( @location( 0 ) position : vec3<f32>,
	@location( 1 ) uv : vec2<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	nodeVar0 = atan2( positionLocal.z, positionLocal.x );
	nodeVar1 = ( pow( ( object.nodeUniform0 * ( positionLocal.y - object.nodeUniform1 ) ), 2.0 ) + ( object.nodeUniform2 - 0.05 ) );
	nodeVar1 = ( nodeVar1 + ( sin( ( ( ( positionLocal.y - ( render.nodeUniform3 * object.nodeUniform4 ) ) * 20.0 ) + ( nodeVar0 * 2.0 ) ) ) * 0.05 ) );
	positionLocal = vec3<f32>( ( cos( nodeVar0 ) * nodeVar1 ), positionLocal.y, ( sin( nodeVar0 ) * nodeVar1 ) );
	varyings.nodeVarying3 = uv;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform11 );
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
