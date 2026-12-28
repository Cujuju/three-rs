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
var<private> inner : f32;
var<private> outer : f32;

// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	inner = ( nodeVarying4.x * 2.0 );
	outer = nodeVarying4.x;

	// result

	output.color = vec4<f32>( inner, outer, 0.0, 1.0 );

	return output;

}
