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
var<private> c : f32;
var<private> a : f32;
var<private> b : f32;
var<private> d : f32;

// codes


@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	c = 1.0;
	a = 0.0;
	b = 0.0;
	d = 0.0;

	if ( ( nodeVarying4.x > 0.5 ) ) {

		c = ( c + 1.0 );
		let nodeConst0 = ( c * 2.0 );
		let nodeConst1 = ( nodeConst0 + nodeConst0 );
		a = nodeConst1;
		

	}

	c = 2.0;
	c = ( c + 1.0 );
	let nodeConst2 = ( c * 2.0 );
	b = ( nodeConst2 + nodeConst2 );
	c = 3.0;
	c = ( c + 1.0 );
	let nodeConst0 = ( c * 2.0 );
	let nodeConst1 = ( nodeConst0 + nodeConst0 );
	d = nodeConst1;

	// result

	output.color = vec4<f32>( a, b, d, c );

	return output;

}
