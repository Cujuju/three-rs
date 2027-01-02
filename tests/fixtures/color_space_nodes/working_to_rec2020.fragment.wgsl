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

	let nodeConst0 = vec4<f32>( nodeVarying3, 0.0, 1.0 );

	// result

	output.color = vec4<f32>( ( mat3x3<f32>( 0.62740390517572, 0.06909725054308001, 0.016391441464999996, 0.32928294857696006, 0.9195404070873201, 0.08801334747723, 0.043313062257260004, 0.011362228870940018, 0.8955952875473601 ) * nodeConst0.xyz ), nodeConst0.w );

	return output;

}
