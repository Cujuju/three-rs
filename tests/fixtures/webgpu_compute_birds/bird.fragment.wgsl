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

struct objectStruct {
	nodeUniform4 : f32,
	nodeUniform11 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	cameraProjectionMatrixInverse : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Output : vec4<f32>;
var<private> positionView : vec3<f32>;
var<private> nodeVar7 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) v_clipSpace : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( vec3<f32>( 0.0, 0.0, 0.0 ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform4 );
	DiffuseColor.w = 1.0;
	Output = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	let nodeConst3 = ( render.cameraProjectionMatrixInverse * v_clipSpace );
	positionView = ( nodeConst3.xyz / vec3<f32>( nodeConst3.w ) );
	nodeVar7 = vec4<f32>( mix( Output.xyz, render.nodeUniform5, smoothstep( render.nodeUniform6, render.nodeUniform7, ( - positionView.z ) ) ), Output.w );
	let nodeConst4 = nodeVar7;
	Output = nodeConst4;

	// result

	output.color = nodeConst4;

	return output;

}
