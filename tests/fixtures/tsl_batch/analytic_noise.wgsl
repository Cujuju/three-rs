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
	nodeUniform0 : vec2<f32>,
	nodeUniform3 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;

// codes
fn tsl_mod_vec2( x : vec2f, y : vec2f ) -> vec2f { return x - y * floor( x / y ); }


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );
	let nodeConst0 = tsl_mod_vec2( ( floor( ( nodeVarying3 * object.nodeUniform0 ) ) + floor( ( ( vec2<f32>( ( ( vec2<u32>( 3242174889u, 2447445414u ) * vec2<u32>( u32( ( 3 + 47 ) ) ) ) >> vec2<u32>( 8u, 8u ) ) ) * vec2<f32>( 5.960464477539063e-8 ) ) * vec2<f32>( 32.0 ) ) ) ), vec2<f32>( 32.0 ) );
	let nodeConst1 = ( ( ( nodeConst0.x * 0.7548776662466927 ) + ( nodeConst0.y * 0.5698402909980532 ) ) + 47.0 );
	nodeVar0 = vec4<f32>( fract( ( ( nodeConst1 * 1.324717957244746 ) * 0.7548776662466927 ) ), fract( ( ( nodeConst1 * 2.649435914489492 ) * 0.5698402909980532 ) ), fract( ( ( nodeConst1 * 3.974153871734238 ) * 0.419875421 ) ), fract( ( ( nodeConst1 * 5.298871828978984 ) * 0.43015970900194667 ) ) );

	// result

	output.color = nodeVar0;

	return output;

}
