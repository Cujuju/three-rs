// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: vec4<f32>
};
var<private> output : OutputStruct;

// uniforms

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> normalViewGeometry : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	normalViewGeometry = normalize( v_normalViewGeometry );
	normalView = normalViewGeometry;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst0 = normalize( normalWorld );
	const nodeConst1 = ( vec3<f32>( 200.0, 100.0, 100.0 ) * vec3<f32>( 0.5 ) );
	let nodeConst2 = ( nodeConst0 >= vec3<f32>( 0.0 ) );

	nodeVar0 = select( ( - nodeConst1 ), nodeConst1, nodeConst2 );


	nodeVar1 = select( min( nodeConst0, vec3<f32>( ( - 0.000001 ) ) ), max( nodeConst0, vec3<f32>( 0.000001 ) ), nodeConst2 );

	let nodeConst3 = ( ( ( nodeVar0 + vec3<f32>( 0.0, -50.0, 0.0 ) ) - v_positionWorld ) / nodeVar1 );
	let nodeConst4 = min( min( nodeConst3.x, nodeConst3.y ), nodeConst3.z );

	// result

	output.color = vec4<f32>( ( ( v_positionWorld + ( nodeConst0 * vec3<f32>( nodeConst4 ) ) ) - vec3<f32>( 0.0, -50.0, 0.0 ) ), 1.0 );

	return output;

}
