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
	nodeUniform0 : mat4x4<f32>,
	nodeUniform1 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( v_positionWorld.xz / vec2<f32>( 1.0 ) );
	let nodeConst1 = fwidth( nodeConst0 );
	let nodeConst2 = ( max( nodeConst1.x, nodeConst1.y ) * 0.5 );
	let nodeConst3 = fract( nodeConst0 );
	DiffuseColor = ( mix( vec4<f32>( 1.0, 1.0, 1.0, 0.0 ), vec4<f32>( 0.5, 0.5, 0.5, 1.0 ), max( smoothstep( ( 0.03 + nodeConst2 ), ( 0.03 - nodeConst2 ), max( abs( ( nodeConst3.x - 0.5 ) ), abs( ( nodeConst3.y - 0.5 ) ) ) ), max( smoothstep( ( 0.005 + nodeConst2 ), ( 0.005 - nodeConst2 ), abs( ( nodeConst3.x - 0.5 ) ) ), smoothstep( ( 0.005 + nodeConst2 ), ( 0.005 - nodeConst2 ), abs( ( nodeConst3.y - 0.5 ) ) ) ) ) ) * vec4<f32>( smoothstep( 30.0, ( 30.0 - 20.0 ), length( v_positionWorld ) ) ) );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
