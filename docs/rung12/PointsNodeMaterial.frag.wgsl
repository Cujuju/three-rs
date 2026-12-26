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

struct nodeUniform1Struct {
	value : array< vec2<f32> >
};
@binding( 0 ) @group( 1 )
var<storage, read> nodeUniform1 : nodeUniform1Struct;

struct objectStruct {
	nodeUniform2 : f32,
	nodeUniform5 : mat4x4<f32>
};
@binding( 1 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) @interpolate(flat, either) nodeVarying3 : u32 ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( ( vec3<f32>( nodeUniform1.value[ nodeVarying3 ], 0.0 ) + vec3<f32>( 1.0, 1.0, 1.0 ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform2 );

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
