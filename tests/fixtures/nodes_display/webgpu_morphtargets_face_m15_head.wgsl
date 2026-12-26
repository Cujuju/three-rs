// Three.js r188 - Node System

// directives


// structs


// uniforms
@binding( 8 ) @group( 1 ) var nodeUniform2 : texture_2d_array<f32>;

struct nodeUniform1Struct {
	value : array< vec4<f32>, 52 >
};
@binding( 7 ) @group( 1 )
var<uniform> nodeUniform1 : nodeUniform1Struct;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform10 : mat3x3<f32>,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : f32,
	nodeUniform14 : mat4x4<f32>,
	nodeUniform16 : mat4x4<f32>,
	nodeUniform18 : f32,
	nodeUniform19 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraWorldMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) nodeVarying5 : vec2<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> morphBase : f32;
var<private> normalLocal : vec3<f32>;
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> v_positionView : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes


@vertex
fn main( @builtin( vertex_index ) vertexIndex : u32,
	@location( 0 ) position : vec3<u32>,
	@location( 1 ) normal : vec3<f32>,
	@location( 2 ) uv : vec2<u32> ) -> VaryingsStruct {

	// flow
	// code

	morphBase = object.nodeUniform0;
	positionLocal = vec3<f32>( position );
	positionLocal = ( positionLocal * vec3<f32>( morphBase ) );
	normalLocal = normal;
	normalLocal = ( normalLocal * vec3<f32>( morphBase ) );

	for ( var i : i32 = 0; i < 52; i ++ ) {

		nodeVar0 = 0.0;
		nodeVar1 = nodeUniform1.value[ i ].x;
		nodeVar0 = nodeVar1;

		if ( ( nodeVar0 != 0.0 ) ) {

			let nodeConst0 = ( ( i32( vertexIndex ) * 2 ) + 0 );
			let nodeConst1 = ( nodeConst0 / 4096 );
			let nodeConst2 = vec2<i32>( ( nodeConst0 - ( nodeConst1 * 4096 ) ), nodeConst1 );
			nodeVar2 = textureLoad( nodeUniform2, nodeConst2, i, u32( 0u ) );
			positionLocal = ( positionLocal + ( nodeVar2 * vec4<f32>( nodeVar0 ) ).xyz );
			let nodeConst3 = ( ( i32( vertexIndex ) * 2 ) + 1 );
			let nodeConst4 = ( nodeConst3 / 4096 );
			let nodeConst5 = vec2<i32>( ( nodeConst3 - ( nodeConst4 * 4096 ) ), nodeConst4 );
			nodeVar3 = textureLoad( nodeUniform2, nodeConst5, i, u32( 0u ) );
			normalLocal = ( normalLocal + ( nodeVar3 * vec4<f32>( nodeVar0 ) ).xyz );
			

		}


	}

	varyings.nodeVarying5 = vec2<f32>( uv );
	varyings.v_normalViewGeometry = normalize( ( render.cameraViewMatrix * vec4<f32>( ( object.nodeUniform10 * normalLocal ), 0.0 ) ).xyz );
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform14 );
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	varyings.v_positionViewDirection = ( - v_positionView );
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
