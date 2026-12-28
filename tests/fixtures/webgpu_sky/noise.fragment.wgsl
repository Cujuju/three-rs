// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: f32
};
var<private> output : OutputStruct;

// uniforms


// vars


// codes
fn tsl_mod_vec2( x : vec2f, y : vec2f ) -> vec2f { return x - y * floor( x / y ); }
fn fn142 ( i : vec2<f32> ) -> vec2<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = fract( ( vec3<f32>( tsl_mod_vec2( i, vec2<f32>( 32.0 ) ), 0.0 ).xyx * vec3<f32>( 0.1031, 0.103, 0.0973 ) ) );
	nodeVar0 = ( nodeVar0 + vec3<f32>( dot( nodeVar0, ( nodeVar0.yzx + vec3<f32>( 33.33 ) ) ) ) );

	return ( ( fract( ( ( nodeVar0.xx + nodeVar0.yz ) * nodeVar0.zy ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) );

}


fn fn143 ( p : vec2<f32> ) -> f32 {

	

	let nodeConst0 = floor( p );
	let nodeConst1 = fract( p );
	let nodeConst2 = ( ( ( nodeConst1 * nodeConst1 ) * nodeConst1 ) * ( ( nodeConst1 * ( ( nodeConst1 * vec2<f32>( 6.0 ) ) - vec2<f32>( 15.0 ) ) ) + vec2<f32>( 10.0 ) ) );

	return ( mix( mix( dot( fn142( nodeConst0 ), nodeConst1 ), dot( fn142( ( nodeConst0 + vec2<f32>( 1.0, 0.0 ) ) ), ( nodeConst1 - vec2<f32>( 1.0, 0.0 ) ) ), nodeConst2.x ), mix( dot( fn142( ( nodeConst0 + vec2<f32>( 0.0, 1.0 ) ) ), ( nodeConst1 - vec2<f32>( 0.0, 1.0 ) ) ), dot( fn142( ( nodeConst0 + vec2<f32>( 1.0, 1.0 ) ) ), ( nodeConst1 - vec2<f32>( 1.0, 1.0 ) ) ), nodeConst2.x ), nodeConst2.y ) * 1.6 );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = fn143( ( nodeVarying0 * vec2<f32>( 32.0 ) ) );

	return output;

}
