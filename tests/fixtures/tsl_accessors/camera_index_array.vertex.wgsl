// Three.js r187dev - Node System

// directives


// structs


// uniforms

struct cameraProjectionMatricesStruct {
	value : array< mat4x4<f32>, 2 >
};
@binding( 0 ) @group( 1 )
var<uniform> cameraProjectionMatrices : cameraProjectionMatricesStruct;

struct cameraViewMatricesStruct {
	value : array< mat4x4<f32>, 2 >
};
@binding( 1 ) @group( 1 )
var<uniform> cameraViewMatrices : cameraViewMatricesStruct;

struct cameraIndexStruct {
	u_cameraIndex : u32
};
@binding( 0 ) @group( 0 )
var<uniform> cameraIndex : cameraIndexStruct;

struct objectStruct {
	nodeUniform3 : mat4x4<f32>
};
@binding( 0 ) @group( 2 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) @interpolate(flat, either) v_cameraIndex : u32,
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

	varyings.v_cameraIndex = cameraIndex.u_cameraIndex;
	modelViewMatrix = ( cameraViewMatrices.value[ varyings.v_cameraIndex ] * object.nodeUniform3 );
	positionLocal = position;
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	let VERTEX_nodeConst0 = ( cameraProjectionMatrices.value[ varyings.v_cameraIndex ] * vec4<f32>( v_positionView, 1.0 ) );
	VERTEX_v_modelViewProjection = VERTEX_nodeConst0;

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
