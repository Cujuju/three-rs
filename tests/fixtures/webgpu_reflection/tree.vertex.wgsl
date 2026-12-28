// Three.js r188 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform11 : mat3x3<f32>,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform15 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform5 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform29 : vec3<f32>,
	nodeUniform17 : vec3<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform20 : mat4x4<f32>,
	nodeUniform21 : f32,
	nodeUniform22 : f32,
	nodeUniform24 : f32,
	nodeUniform25 : vec2<f32>,
	nodeUniform26 : f32,
	nodeUniform30 : vec3<f32>,
	nodeUniform31 : f32,
	nodeUniform32 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) v_positionViewDirection : vec3<f32>,
	@location( 3 ) v_positionWorld : vec3<f32>,
	@location( 4 ) nodeVarying6 : vec2<f32>,
	@location( 5 ) nodeVarying7 : vec3<f32>,
	@location( 6 ) nodeVarying8 : vec3<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> normalLocal : vec3<f32>;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes


@vertex
fn main( @location( 0 ) position : vec3<f32>,
	@location( 1 ) uv : vec2<f32>,
	@location( 2 ) normal : vec3<f32>,
	@location( 3 ) nodeAttribute0 : vec3<f32>,
	@location( 4 ) nodeAttribute3 : vec3<f32>,
	@location( 5 ) nodeAttribute4 : vec3<f32>,
	@location( 6 ) nodeAttribute6 : vec3<f32> ) -> VaryingsStruct {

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
	varyings.nodeVarying6 = uv;
	varyings.nodeVarying7 = nodeAttribute6;
	normalLocal = normal;
	varyings.v_normalViewGeometry = normalize( ( render.cameraViewMatrix * vec4<f32>( ( object.nodeUniform11 * normalLocal ), 0.0 ) ).xyz );
	varyings.nodeVarying8 = nodeAttribute0;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform15 );
	varyings.v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	varyings.v_positionViewDirection = ( - varyings.v_positionView );
	varyings.v_positionWorld = ( object.nodeUniform15 * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( varyings.v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
