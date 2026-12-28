// Three.js r188 - Node System

// directives


// structs


// uniforms
@binding( 4 ) @group( 1 ) var nodeUniform3 : texture_2d_array<f32>;

struct nodeUniform2Struct {
	value : array< vec4<f32>, 1 >
};
@binding( 3 ) @group( 1 )
var<uniform> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform4Struct {
	value : array< vec4<f32>, 1 >
};
@binding( 5 ) @group( 1 )
var<uniform> nodeUniform4 : nodeUniform4Struct;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : f32,
	nodeUniform5 : vec3<f32>,
	nodeUniform7 : mat3x3<f32>,
	nodeUniform8 : f32,
	nodeUniform13 : mat4x4<f32>,
	nodeUniform16 : mat4x4<f32>,
	nodeUniform19 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform14 : mat4x4<f32>,
	nodeUniform17 : mat4x4<f32>,
	nodeUniform18 : mat4x4<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform11 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) positionPrevious : vec3<f32>,
	@location( 1 ) positionLocal : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) nodeVarying4 : vec2<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> morphBase : f32;
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec4<f32>;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes


@vertex
fn main( @builtin( vertex_index ) vertexIndex : u32,
	@location( 0 ) position : vec3<f32>,
	@location( 1 ) uv : vec2<f32> ) -> VaryingsStruct {

	// flow
	// code

	morphBase = object.nodeUniform0;
	varyings.positionPrevious = position;
	varyings.positionPrevious = ( varyings.positionPrevious * vec3<f32>( object.nodeUniform1 ) );
	varyings.positionLocal = position;
	varyings.positionLocal = ( varyings.positionLocal * vec3<f32>( morphBase ) );

	for ( var i : i32 = 0; i < 1; i ++ ) {

		nodeVar0 = 0.0;
		nodeVar1 = nodeUniform2.value[ i ].x;
		nodeVar0 = nodeVar1;

		if ( ( nodeVar0 != 0.0 ) ) {

			let nodeConst0 = ( ( i32( vertexIndex ) * 1 ) + 0 );
			let nodeConst1 = ( nodeConst0 / 1734 );
			let nodeConst2 = vec2<i32>( ( nodeConst0 - ( nodeConst1 * 1734 ) ), nodeConst1 );
			nodeVar2 = textureLoad( nodeUniform3, nodeConst2, i, u32( 0u ) );
			varyings.positionLocal = ( varyings.positionLocal + ( nodeVar2 * vec4<f32>( nodeVar0 ) ).xyz );
			

		}

		nodeVar3 = 0.0;
		nodeVar3 = nodeUniform4.value[ i ].x;

		if ( ( nodeVar3 != 0.0 ) ) {

			let nodeConst3 = ( ( i32( vertexIndex ) * 1 ) + 0 );
			let nodeConst4 = ( nodeConst3 / 1734 );
			let nodeConst5 = vec2<i32>( ( nodeConst3 - ( nodeConst4 * 1734 ) ), nodeConst4 );
			nodeVar4 = textureLoad( nodeUniform3, nodeConst5, i, u32( 0u ) );
			varyings.positionPrevious = ( varyings.positionPrevious + ( nodeVar4 * vec4<f32>( nodeVar3 ) ).xyz );
			

		}


	}

	varyings.nodeVarying4 = uv;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform13 );
	varyings.v_positionView = ( modelViewMatrix * vec4<f32>( varyings.positionLocal, 1.0 ) ).xyz;
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( varyings.v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
