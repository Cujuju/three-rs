// Three.js r188 - Node System

// directives
enable clip_distances;

// structs


// uniforms

struct cameraViewMatricesStruct {
	value : array< mat4x4<f32>, 2 >
};
@binding( 2 ) @group( 0 )
var<uniform> cameraViewMatrices : cameraViewMatricesStruct;

struct cameraWorldMatricesStruct {
	value : array< mat4x4<f32>, 2 >
};
@binding( 3 ) @group( 0 )
var<uniform> cameraWorldMatrices : cameraWorldMatricesStruct;

struct nodeUniform8Struct {
	value : array< vec4<f32>, 1 >
};
@binding( 4 ) @group( 0 )
var<uniform> nodeUniform8 : nodeUniform8Struct;

struct cameraProjectionMatricesStruct {
	value : array< mat4x4<f32>, 2 >
};
@binding( 5 ) @group( 0 )
var<uniform> cameraProjectionMatrices : cameraProjectionMatricesStruct;

struct cameraIndexStruct {
	u_cameraIndex : u32
};
@binding( 0 ) @group( 1 )
var<uniform> cameraIndex : cameraIndexStruct;

struct objectStruct {
	nodeUniform2 : mat4x4<f32>,
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : f32
};
@binding( 0 ) @group( 2 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) @interpolate(flat, either) v_cameraIndex : u32,
	@location( 1 ) v_positionView : vec3<f32>,
	@builtin( clip_distances ) hw_clip_distances : array<f32, 1 >,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes


@vertex
fn main( @location( 0 ) position : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	varyings.v_cameraIndex = cameraIndex.u_cameraIndex;
	modelViewMatrix = ( cameraViewMatrices.value[ varyings.v_cameraIndex ] * object.nodeUniform2 );
	positionLocal = position;
	varyings.v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	var nodeVar1 : vec3<f32> = varyings.v_positionView;

	for ( var i : i32 = 0; i < 1; i ++ ) {

		varyings.hw_clip_distances[ i ] = ( - ( dot( ( cameraWorldMatrices.value[ varyings.v_cameraIndex ] * vec4<f32>( nodeVar1, 1.0 ) ).xyz, nodeUniform8.value[ i ].xyz ) - nodeUniform8.value[ i ].w ) );

	}

	VERTEX_v_modelViewProjection = ( cameraProjectionMatrices.value[ varyings.v_cameraIndex ] * vec4<f32>( nodeVar1, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
