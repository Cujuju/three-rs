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
@binding( 1 ) @group( 1 ) var nodeUniform0 : texture_2d_array<f32>;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform4 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : f32;

// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, nodeVarying3.xy, i32( nodeVarying3.z ) ).x;
	DiffuseColor = vec4<f32>( vec3<f32>( nodeVar0 ), 0.25 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );

	// result

	output.color = vec4<f32>( vec3<f32>( ( DiffuseColor.x * ( ( nodeVarying3.z / 109.0 ) * DiffuseColor.x ) ) ), ( DiffuseColor.x * DiffuseColor.w ) );

	return output;

}
