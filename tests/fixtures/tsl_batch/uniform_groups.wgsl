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

struct lateStruct {
	nodeUniform0 : f32
};
@binding( 0 ) @group( 5 )
var<uniform> late : lateStruct;

struct earlyStruct {
	nodeUniform1 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> early : earlyStruct;

struct frameStruct {
	nodeUniform2 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> frame : frameStruct;

struct objectStruct {
	nodeUniform3 : f32,
	nodeUniform7 : mat4x4<f32>
};
@binding( 0 ) @group( 3 )
var<uniform> object : objectStruct;

struct plainStruct {
	nodeUniform4 : f32
};
@binding( 0 ) @group( 4 )
var<uniform> plain : plainStruct;

// vars


// codes


@fragment
fn main(  ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( late.nodeUniform0, early.nodeUniform1, ( frame.nodeUniform2 + object.nodeUniform3 ), plain.nodeUniform4 );

	return output;

}
