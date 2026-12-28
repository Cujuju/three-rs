// Three.js r187dev - Node System

// directives


// structs


// uniforms
@binding( 0 ) @group( 1 ) var nodeUniform0 : texture_2d<u32>;
@binding( 1 ) @group( 1 ) var nodeUniform1 : texture_2d<f32>;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform4 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) @interpolate(flat, either) vBatchIndirectId : u32,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : u32;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> normalLocal : vec3<f32>;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes


@vertex
fn main( @builtin( instance_index ) instanceIndex : u32,
	@location( 0 ) position : vec3<f32>,
	@location( 1 ) normal : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	let nodeConst0 = i32( textureDimensions( nodeUniform0, 0 ).x );
	let nodeConst1 = i32( instanceIndex );
	let nodeConst2 = ( nodeConst1 % nodeConst0 );
	let nodeConst3 = ( nodeConst1 / nodeConst0 );
	nodeVar0 = textureLoad( nodeUniform0, vec2<i32>( nodeConst2, nodeConst3 ), u32( 0u ) ).x;
	varyings.vBatchIndirectId = nodeVar0;
	let nodeConst4 = i32( textureDimensions( nodeUniform1, 0 ).x );
	let nodeConst5 = i32( ( f32( nodeVar0 ) * 4.0 ) );
	let nodeConst6 = ( nodeConst5 % nodeConst4 );
	let nodeConst7 = ( nodeConst5 / nodeConst4 );
	positionLocal = position;
	nodeVar1 = textureLoad( nodeUniform1, vec2<i32>( nodeConst6, nodeConst7 ), u32( 0u ) );
	nodeVar2 = textureLoad( nodeUniform1, vec2<i32>( ( nodeConst6 + 1 ), nodeConst7 ), u32( 0u ) );
	nodeVar3 = textureLoad( nodeUniform1, vec2<i32>( ( nodeConst6 + 2 ), nodeConst7 ), u32( 0u ) );
	nodeVar4 = textureLoad( nodeUniform1, vec2<i32>( ( nodeConst6 + 3 ), nodeConst7 ), u32( 0u ) );
	let nodeConst8 = mat4x4<f32>( nodeVar1, nodeVar2, nodeVar3, nodeVar4 );
	positionLocal = ( nodeConst8 * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	normalLocal = normal;
	let nodeConst9 = mat3x3<f32>( nodeConst8[ 0 ].xyz, nodeConst8[ 1 ].xyz, nodeConst8[ 2 ].xyz );
	normalLocal = ( nodeConst9 * ( normalLocal / vec3<f32>( dot( nodeConst9[ 0u ], nodeConst9[ 0u ] ), dot( nodeConst9[ 1u ], nodeConst9[ 1u ] ), dot( nodeConst9[ 2u ], nodeConst9[ 2u ] ) ) ) );
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform4 );
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	let VERTEX_nodeConst10 = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );
	VERTEX_v_modelViewProjection = VERTEX_nodeConst10;

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
