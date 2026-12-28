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
	value : array< vec3<f32> >
};
@binding( 0 ) @group( 1 )
var<storage, read> nodeUniform1 : nodeUniform1Struct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : f32;

// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32>,
	@location( 1 ) @interpolate(flat, either) nodeVarying4 : u32 ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( ( vec3<f32>( nodeVarying3, 0.0 ) * nodeUniform1.value[ nodeVarying4 ] ), 1.0 );
	let nodeConst0 = ( ( nodeVarying3 * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) );
	let nodeConst1 = dot( nodeConst0, nodeConst0 );
	nodeVar0 = fwidth( nodeConst1 );
	DiffuseColor.w = ( DiffuseColor.w * ( 1.0 - smoothstep( ( 1.0 - nodeVar0 ), ( nodeVar0 + 1.0 ), nodeConst1 ) ) );

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
