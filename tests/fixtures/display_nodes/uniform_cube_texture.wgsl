// Three.js r187dev - Node System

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
@binding( 2 ) @group( 1 ) var nodeUniform5_sampler : sampler;
@binding( 3 ) @group( 1 ) var nodeUniform5 : texture_cube<f32>;
@binding( 4 ) @group( 1 ) var nodeUniform6_sampler : sampler;
@binding( 5 ) @group( 1 ) var nodeUniform6 : texture_cube<f32>;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraWorldMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> positionViewDirection : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> reflectVector : vec3<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionViewDirection : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) nodeVarying6 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	positionViewDirection = normalize( v_positionViewDirection );
	normalViewGeometry = normalize( v_normalViewGeometry );
	normalView = normalViewGeometry;
	reflectVector = normalize( ( render.cameraWorldMatrix * vec4<f32>( reflect( ( - positionViewDirection ), normalView ), 0.0 ) ).xyz );
	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, vec3<f32>( ( - reflectVector.x ), reflectVector.yz ) );
	nodeVar1 = textureSample( nodeUniform5, nodeUniform5_sampler, vec3<f32>( ( - reflectVector.x ), reflectVector.yz ) );
	let nodeConst0 = vec3<f32>( nodeVarying6, 1.0 );
	nodeVar2 = textureSample( nodeUniform6, nodeUniform6_sampler, vec3<f32>( ( - nodeConst0.x ), nodeConst0.yz ) );

	// result

	output.color = ( ( nodeVar0 + nodeVar1 ) + nodeVar2 );

	return output;

}
