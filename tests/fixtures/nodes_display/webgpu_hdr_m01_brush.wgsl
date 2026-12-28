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
	intensity : f32,
	radius : f32,
	hardness : f32,
	nodeUniform5 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = pow( ( 1.0 - clamp( ( length( ( nodeVarying3 - vec2<f32>( 0.5 ) ) ) / object.radius ), 0.0, 1.0 ) ), ( ( object.hardness * 8.0 ) + 1.0 ) );
	DiffuseColor = vec4<f32>( ( object.intensity * nodeConst0 ) );
	DiffuseColor.w = ( DiffuseColor.w * nodeConst0 );

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
