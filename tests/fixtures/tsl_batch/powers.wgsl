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


// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( ( nodeVarying3.x * nodeVarying3.x ), ( ( nodeVarying3.y * nodeVarying3.y ) * nodeVarying3.y ), ( ( ( nodeVarying3.x * nodeVarying3.x ) * nodeVarying3.x ) * nodeVarying3.x ), ( ( abs( ( nodeVarying3.x - nodeVarying3.y ) ) + ( sign( nodeVarying3.x ) * pow( abs( nodeVarying3.x ), 0.3333333333333333 ) ) ) + dot( nodeVarying3, nodeVarying3 ) ) );

	return output;

}
