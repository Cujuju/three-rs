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


// vars


// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec4<f32>( vec4<f32>( nodeVarying4, 0.0, 1.0 ).x, vec4<f32>( nodeVarying4, 0.0, 1.0 ).y, 0.5, vec4<f32>( nodeVarying4, 0.0, 1.0 ).w );

	// result

	output.color = ( nodeConst0 + nodeConst0 );

	return output;

}
