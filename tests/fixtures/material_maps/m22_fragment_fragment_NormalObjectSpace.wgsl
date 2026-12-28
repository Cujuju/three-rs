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
@binding( 1 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform1 : mat3x3<f32>,
	nodeUniform3 : mat3x3<f32>,
	nodeUniform4 : vec2<f32>,
	nodeUniform5 : f32,
	nodeUniform8 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> normalView : vec3<f32>;
var<private> Output : vec4<f32>;

// codes
fn sRGBTransferEOTF ( color : vec3<f32> ) -> vec3<f32> {

	


	return mix( pow( ( ( color * vec3<f32>( 0.9478672986 ) ) + vec3<f32>( 0.0521327014 ) ), vec3<f32>( 2.4 ) ), ( color * vec3<f32>( 0.0773993808 ) ), vec3<f32>( ( color <= vec3<f32>( 0.04045 ) ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform2, nodeUniform2_sampler, ( object.nodeUniform3 * vec3<f32>( nodeVarying4, 1.0 ) ).xy );
	let nodeConst0 = ( ( nodeVar0 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) );
	normalView = normalize( ( render.cameraViewMatrix * vec4<f32>( ( object.nodeUniform1 * vec3<f32>( ( nodeConst0.xy * object.nodeUniform4 ), nodeConst0.z ) ), 0.0 ) ).xyz );
	let nodeConst1 = vec4<f32>( ( ( normalView * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ), object.nodeUniform5 );
	DiffuseColor = vec4<f32>( sRGBTransferEOTF( nodeConst1.xyz ), nodeConst1.w );
	let nodeConst2 = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst2;

	// result

	output.color = nodeConst2;

	return output;

}
