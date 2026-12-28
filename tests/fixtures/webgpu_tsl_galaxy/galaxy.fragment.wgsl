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
	nodeUniform4 : u32,
	nodeUniform6 : vec3<f32>,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : u32,
	nodeUniform9 : f32,
	nodeUniform12 : mat4x4<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;

// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}




@fragment
fn main( @location( 0 ) @interpolate(flat, either) nodeVarying3 : u32,
	@location( 1 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst4 = ( ( nodeVarying3 * 4u ) + ( object.nodeUniform8 ^ 2246822507u ) );
	DiffuseColor = vec4<f32>( mix( object.nodeUniform6, object.nodeUniform7, ( 1.0 - pow( ( 1.0 - mix( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst4 ), fn5( ( nodeConst4 + 1u ) ), fn5( ( nodeConst4 + 2u ) ), fn5( ( nodeConst4 + 3u ) ) ) ).x ), 2.0 ) ) ), ( ( 0.1 / length( ( nodeVarying4 - vec2<f32>( 0.5 ) ) ) ) - 0.2 ) );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform9 );

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
