// Three.js r188 - Node System

// directives


// structs


// uniforms
@binding( 3 ) @group( 1 ) var nodeUniform0 : texture_2d<f32>;
@binding( 4 ) @group( 1 ) var nodeUniform1 : texture_2d_array<f32>;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform20 : vec3<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform17 : vec3<f32>,
	cameraWorldMatrix : mat4x4<f32>,
	nodeUniform23 : vec3<f32>,
	nodeUniform24 : f32,
	nodeUniform25 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : f32,
	nodeUniform15 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) vInstanceColor : vec3<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> morphBase : f32;
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec4<f32>;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes


@vertex
fn main( @builtin( instance_index ) instanceIndex : u32,
	@builtin( vertex_index ) vertexIndex : u32,
	@location( 0 ) position : vec3<f32>,
	@location( 1 ) nodeAttribute2 : vec4<f32>,
	@location( 2 ) nodeAttribute3 : vec4<f32>,
	@location( 3 ) nodeAttribute4 : vec4<f32>,
	@location( 4 ) nodeAttribute5 : vec4<f32>,
	@location( 5 ) nodeAttribute6 : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	nodeVar0 = textureLoad( nodeUniform0, vec2<i32>( i32( 0.0 ), i32( instanceIndex ) ), u32( 0u ) ).x;
	morphBase = nodeVar0;
	positionLocal = position;
	positionLocal = ( positionLocal * vec3<f32>( morphBase ) );

	for ( var i : i32 = 0; i < 15; i ++ ) {

		nodeVar1 = 0.0;
		nodeVar2 = textureLoad( nodeUniform0, vec2<i32>( ( i + 1 ), i32( instanceIndex ) ), u32( 0u ) ).x;
		nodeVar1 = nodeVar2;

		if ( ( nodeVar1 != 0.0 ) ) {

			let nodeConst0 = ( ( i32( vertexIndex ) * 1 ) + 0 );
			let nodeConst1 = ( nodeConst0 / 796 );
			let nodeConst2 = vec2<i32>( ( nodeConst0 - ( nodeConst1 * 796 ) ), nodeConst1 );
			nodeVar3 = textureLoad( nodeUniform1, nodeConst2, i, u32( 0u ) );
			positionLocal = ( positionLocal + ( nodeVar3 * vec4<f32>( nodeVar1 ) ).xyz );
			

		}


	}

	positionLocal = ( mat4x4<f32>( nodeAttribute2, nodeAttribute3, nodeAttribute4, nodeAttribute5 ) * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	varyings.vInstanceColor = nodeAttribute6;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform15 );
	varyings.v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	varyings.v_positionViewDirection = ( - varyings.v_positionView );
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( varyings.v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
