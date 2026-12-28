// Three.js r188 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform6 : f32,
	nodeUniform9 : mat4x4<f32>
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
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec3<f32>;

// codes


@vertex
fn main( @location( 0 ) position : vec3<f32>,
	@location( 1 ) nodeAttribute0 : vec3<f32>,
	@location( 2 ) nodeAttribute3 : vec3<f32>,
	@location( 3 ) nodeAttribute4 : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	let nodeConst0 = abs( ( nodeAttribute0.y - object.nodeUniform1 ) );
	let nodeConst1 = abs( ( nodeAttribute0.y - object.nodeUniform2 ) );
	nodeVar0 = ( positionLocal + nodeAttribute3 );
	let nodeConst2 = normalize( position );

	if ( ( nodeConst1 <= 0.15 ) ) {

		nodeVar1 = ( ( 0.15 - nodeConst1 ) * ( ( 1.7 - nodeAttribute0.y ) * 10.0 ) );

	} else {


		if ( ( nodeConst0 <= 0.15 ) ) {

			nodeVar2 = ( ( 0.15 - nodeConst0 ) * ( ( 1.7 - nodeAttribute0.y ) * 10.0 ) );

		} else {

			nodeVar2 = 0.0;

		}

		nodeVar1 = nodeVar2;

	}

	positionLocal = ( ( ( ( nodeVar0 + ( nodeConst2 * vec3<f32>( ( nodeVar1 + nodeAttribute0.x ) ) ) ) - ( nodeConst2 * vec3<f32>( nodeVar1 ) ) ) + ( nodeAttribute4 * vec3<f32>( ( nodeVar1 * 1.0 ) ) ) ) + ( nodeAttribute4 * vec3<f32>( abs( ( sin( ( render.nodeUniform5 + ( nodeAttribute0.z * 2.0 ) ) ) * 1.5 ) ) ) ) );
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform9 );
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
