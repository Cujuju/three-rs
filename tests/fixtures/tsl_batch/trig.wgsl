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

	output.color = vec4<f32>( ( ( ( atan( nodeVarying3.x ) + acos( nodeVarying3.x ) ) + asin( nodeVarying3.x ) ) + tan( nodeVarying3.x ) ), ( ( sinh( nodeVarying3.x ) + cosh( nodeVarying3.x ) ) + tanh( nodeVarying3.x ) ), ( ( asinh( nodeVarying3.x ) + acosh( ( nodeVarying3.x + 1.0 ) ) ) + atanh( ( nodeVarying3.x * 0.5 ) ) ), ( ( ( round( nodeVarying3.x ) + trunc( nodeVarying3.y ) ) + degrees( nodeVarying3.x ) ) + radians( nodeVarying3.y ) ) );

	return output;

}
