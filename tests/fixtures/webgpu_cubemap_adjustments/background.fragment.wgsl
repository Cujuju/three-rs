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
@binding( 0 ) @group( 1 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform0 : texture_cube<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform6_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform6 : texture_cube<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform4 : f32,
	nodeUniform5 : f32,
	nodeUniform8 : f32,
	nodeUniform11 : mat3x3<f32>,
	nodeUniform18 : f32
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform17 : f32,
	nodeUniform3 : mat4x4<f32>,
	nodeUniform7 : mat4x4<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform9 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> positionWorldDirection : vec3<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> workingLuminanceCoefficients : vec3<f32>;

// codes
fn fn44 ( color : vec3<f32>, adjustment : f32 ) -> vec3<f32> {

	

	let nodeConst0 = cos( adjustment );

	return max( ( ( color * vec3<f32>( nodeConst0 ) ) + ( ( cross( vec3<f32>( 0.57735, 0.57735, 0.57735 ), color ) * vec3<f32>( sin( adjustment ) ) ) + ( vec3<f32>( 0.57735, 0.57735, 0.57735 ) * vec3<f32>( ( dot( vec3<f32>( 0.57735, 0.57735, 0.57735 ), color ) * ( 1.0 - nodeConst0 ) ) ) ) ) ), vec3<f32>( 0.0 ) );

}


fn fn42 ( color : vec3<f32>, adjustment : f32, luminanceCoefficients : vec3<f32> ) -> vec3<f32> {

	


	return max( mix( vec3<f32>( dot( color, luminanceCoefficients ) ), color, adjustment ), vec3<f32>( 0.0 ) );

}




@fragment
fn main( @location( 0 ) v_normalWorldGeometry : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) v_positionWorldDirection : vec3<f32>,
	@location( 3 ) positionLocal : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	positionWorldDirection = normalize( v_positionWorldDirection );
	let nodeConst0 = ( object.nodeUniform1 * ( vec4<f32>( positionWorldDirection, 1.0 ) * render.nodeUniform3 ) );
	let nodeConst1 = clamp( object.nodeUniform5, 0.0, 1.0 );
	nodeVar0 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, vec3<f32>( ( - nodeConst0.x ), nodeConst0.yz ), ( ( object.nodeUniform4 * nodeConst1 ) * ( 2.0 - nodeConst1 ) ) );
	let nodeConst2 = ( object.nodeUniform1 * ( vec4<f32>( positionWorldDirection, 1.0 ) * render.nodeUniform7 ) );
	let nodeConst3 = clamp( object.nodeUniform5, 0.0, 1.0 );
	nodeVar1 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, vec3<f32>( ( - nodeConst2.x ), nodeConst2.yz ), ( ( object.nodeUniform8 * nodeConst3 ) * ( 2.0 - nodeConst3 ) ) );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = ( normalViewGeometry * vec3<f32>( -1.0 ) );
	normalView = NORMAL_normalView;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	workingLuminanceCoefficients = vec3<f32>( 0.2126, 0.7152, 0.0722 );
	DiffuseColor = ( vec4<f32>( fn42( fn44( ( mix( mix( nodeVar0.xyz, nodeVar1.xyz, clamp( ( positionLocal.y + render.nodeUniform9 ), 0.0, 1.0 ) ), normalWorld, render.nodeUniform13 ) * vec3<f32>( render.nodeUniform14 ) ), render.nodeUniform15 ), render.nodeUniform16, workingLuminanceCoefficients ), 1.0 ) * vec4<f32>( render.nodeUniform17 ) );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform18 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
