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

struct renderStruct {
	nodeUniform0 : vec2<f32>,
	nodeUniform1 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform2 : f32,
	nodeUniform5 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( fragCoord.xy / render.nodeUniform0 );
	DiffuseColor = ( vec4<f32>( ( mix( vec3<f32>( 0.34670405634441115, 0.24228112245478564, 0.9301108583738498 ), vec3<f32>( 0.8879231178794776, 0.6104955708001716, 0.6104955708001716 ), nodeConst0.y ) * ( vec3<f32>( ( 1.0 - ( ( clamp( ( ( distance( nodeConst0, vec2<f32>( 0.5 ) ) - 0.3 ) / ( 0.8 - 0.3 ) ), 0.0, 1.0 ) * ( 1.0 - 0.0 ) ) + 0.0 ) ) ) * ( vec3<f32>( 0.38642943377667954, 0.2746773120495699, 0.9215818562755338 ) * vec3<f32>( 4.0 ) ) ) ), 1.0 ) * vec4<f32>( render.nodeUniform1 ) );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform2 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
