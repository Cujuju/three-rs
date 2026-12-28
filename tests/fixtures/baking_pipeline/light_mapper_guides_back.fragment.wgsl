// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : vec4<f32>,
	
};
var<private> output : OutputType;

// uniforms


// vars
var<private> normalWorldGeometry : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) v_normalWorldGeometry : vec3<f32>,
	@location( 2 ) nodeVarying4 : f32 ) -> OutputType {

	// flow
	// code

	let nodeConst0 = vec4<f32>( v_positionWorld, ( round( nodeVarying4 ) + 1.0 ) );
	output.m0 = nodeConst0;
	normalWorldGeometry = normalize( v_normalWorldGeometry );
	let nodeConst1 = vec4<f32>( normalize( ( - normalWorldGeometry ) ), 1.0 );
	output.m1 = nodeConst1;

	// result

	return output;

}
