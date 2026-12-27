// Three.js r188 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying2 : vec2<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> v_positionWorld : vec3<f32>;

// codes


@vertex
fn main( @location( 0 ) position : vec3<f32>,
	@location( 1 ) uv : vec2<f32>,
	@location( 2 ) nodeAttribute0 : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	positionLocal = ( position + nodeAttribute0 );
	varyings.nodeVarying2 = uv;
	nodeVar0 = object.nodeUniform2;
	v_positionWorld = ( object.nodeUniform2 * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	let nodeConst0 = ( v_positionWorld - ( object.nodeUniform2 * vec4<f32>( position, 0.0 ) ).xyz );
	nodeVar0[ 3u ][ 0u ] = nodeConst0.x;
	nodeVar0[ 3u ][ 1u ] = nodeConst0.y;
	nodeVar0[ 3u ][ 2u ] = nodeConst0.z;
	var nodeVar1 : mat4x4<f32> = ( render.cameraViewMatrix * nodeVar0 );
	let nodeConst1 = ( render.cameraPosition - nodeVar0[ 3u ].xyz );
	let nodeConst2 = normalize( vec3<f32>( nodeConst1.x, 0.0, nodeConst1.z ) );
	let nodeConst3 = ( ( render.cameraViewMatrix * vec4<f32>( vec3<f32>( nodeConst2.z, 0.0, ( - nodeConst2.x ) ), 0.0 ) ).xyz * vec3<f32>( length( object.nodeUniform2[ 0u ] ) ) );
	nodeVar1[ 0u ][ 0u ] = nodeConst3.x;
	nodeVar1[ 0u ][ 1u ] = nodeConst3.y;
	nodeVar1[ 0u ][ 2u ] = nodeConst3.z;
	let nodeConst4 = ( render.cameraViewMatrix[ 1u ].xyz * vec3<f32>( length( object.nodeUniform2[ 1u ] ) ) );
	nodeVar1[ 1u ][ 0u ] = nodeConst4.x;
	nodeVar1[ 1u ][ 1u ] = nodeConst4.y;
	nodeVar1[ 1u ][ 2u ] = nodeConst4.z;
	let nodeConst5 = ( ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 0.0 ) ).xyz * vec3<f32>( length( object.nodeUniform2[ 2u ] ) ) );
	nodeVar1[ 2u ][ 0u ] = nodeConst5.x;
	nodeVar1[ 2u ][ 1u ] = nodeConst5.y;
	nodeVar1[ 2u ][ 2u ] = nodeConst5.z;

	// result

	varyings.builtinClipSpace = ( ( render.cameraProjectionMatrix * nodeVar1 ) * vec4<f32>( position, 1.0 ) );

	return varyings;

}
