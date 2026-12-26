// Three.js r188 - Node System

// directives


// structs


// uniforms
@binding( 2 ) @group( 1 ) var nodeUniform2 : texture_2d_array<f32>;

struct nodeUniform1Struct {
	value : array< vec4<f32>, 1 >
};
@binding( 1 ) @group( 1 )
var<uniform> nodeUniform1 : nodeUniform1Struct;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : f32,
	nodeUniform7 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying1 : vec4<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> morphBase : f32;
var<private> morphColorSum : vec4<f32>;
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec3<f32>;

// codes


@vertex
fn main( @builtin( vertex_index ) vertexIndex : u32,
	@location( 0 ) position : vec3<f32>,
	@location( 1 ) color : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	morphBase = object.nodeUniform0;
	positionLocal = position;
	positionLocal = ( positionLocal * vec3<f32>( morphBase ) );
	morphColorSum = vec4<f32>( 0.0 );

	for ( var i : i32 = 0; i < 1; i ++ ) {

		nodeVar0 = 0.0;
		nodeVar1 = nodeUniform1.value[ i ].x;
		nodeVar0 = nodeVar1;

		if ( ( nodeVar0 != 0.0 ) ) {

			let nodeConst0 = ( ( i32( vertexIndex ) * 3 ) + 0 );
			let nodeConst1 = ( nodeConst0 / 1458 );
			let nodeConst2 = vec2<i32>( ( nodeConst0 - ( nodeConst1 * 1458 ) ), nodeConst1 );
			nodeVar2 = textureLoad( nodeUniform2, nodeConst2, i, u32( 0u ) );
			positionLocal = ( positionLocal + ( nodeVar2 * vec4<f32>( nodeVar0 ) ).xyz );
			let nodeConst3 = ( ( i32( vertexIndex ) * 3 ) + 2 );
			let nodeConst4 = ( nodeConst3 / 1458 );
			let nodeConst5 = vec2<i32>( ( nodeConst3 - ( nodeConst4 * 1458 ) ), nodeConst4 );
			nodeVar3 = textureLoad( nodeUniform2, nodeConst5, i, u32( 0u ) );
			nodeVar4 = ( morphColorSum.xyz + ( nodeVar3 * vec4<f32>( nodeVar0 ) ).xyz );
			morphColorSum.x = nodeVar4[ 0 ];
			morphColorSum.y = nodeVar4[ 1 ];
			morphColorSum.z = nodeVar4[ 2 ];
			

		}


	}

	let nodeConst6 = vec4<f32>( color, 1.0 );
	varyings.nodeVarying1 = vec4<f32>( ( ( nodeConst6.xyz * vec3<f32>( morphBase ) ) + morphColorSum.xyz ), nodeConst6.w );
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform7 );
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
