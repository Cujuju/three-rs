// Three.js r188 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : vec3<f32>,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : u32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform20 : f32,
	nodeUniform22 : f32,
	nodeUniform23 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform19 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying0 : vec3<f32>,
	@location( 1 ) nodeVarying1 : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@location( 3 ) nodeVarying4 : vec3<f32>,
	@location( 4 ) nodeVarying5 : vec3<f32>,
	@location( 5 ) nodeVarying6 : vec3<f32>,
	@location( 6 ) nodeVarying7 : vec3<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec3<f32>;

// codes


@vertex
fn main( @location( 0 ) position : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	let nodeConst0 = normalize( object.nodeUniform2 );
	let nodeConst1 = max( 0.0, nodeConst0.y );
	varyings.nodeVarying0 = ( exp( ( - ( ( object.nodeUniform0 * vec3<f32>( ( object.nodeUniform1 * 0.016 ) ) ) * vec3<f32>( ( 1.0 / sqrt( ( ( nodeConst1 * nodeConst1 ) + 0.004 ) ) ) ) ) ) ) * vec3<f32>( ( 1000.0 * max( 0.0, ( 1.0 - exp( ( - ( ( 1.6110731556870734 - acos( clamp( nodeConst0.y, -1.0, 1.0 ) ) ) / 1.5 ) ) ) ) ) ) ) );
	let nodeConst2 = ( vec3<f32>( 0.000005804542996261093, 0.000013562911419845635, 0.000030265902468824876 ) * vec3<f32>( max( 0.0, ( object.nodeUniform3 - ( 1.0 - ( 1.0 - clamp( ( 1.0 - exp( nodeConst0.y ) ), 0.0, 1.0 ) ) ) ) ) ) );
	varyings.nodeVarying1 = nodeConst2;
	positionLocal = position;
	varyings.v_positionWorld = ( object.nodeUniform4 * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	varyings.nodeVarying4 = nodeConst0;
	let nodeConst6 = ( vec3<f32>( ( ( ( 0.434 * ( ( 0.2 * object.nodeUniform6 ) * 1e-17 ) ) * 407904795438610.94 ) * object.nodeUniform7 ) ) * object.nodeUniform8 );
	varyings.nodeVarying5 = ( nodeConst6 * object.nodeUniform9 );
	varyings.nodeVarying6 = nodeConst6;
	let nodeConst41 = max( 0.0, ( nodeConst0.y + 0.03 ) );
	varyings.nodeVarying7 = exp( ( - ( ( ( nodeConst2 * vec3<f32>( 4600.0 ) ) + ( nodeConst6 * vec3<f32>( 190.0 ) ) ) * vec3<f32>( ( 2.0 / ( nodeConst41 + sqrt( ( ( nodeConst41 * nodeConst41 ) + 0.012 ) ) ) ) ) ) ) );
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform4 );
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );
	VERTEX_v_modelViewProjection.z = VERTEX_v_modelViewProjection.w;

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
