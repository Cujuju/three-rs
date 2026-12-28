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
@binding( 1 ) @group( 1 ) var nodeUniform8_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform8 : texture_2d<f32>;

struct renderStruct {
	nodeUniform3 : f32,
	nodeUniform5 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform4 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform11 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( render.nodeUniform5 * object.nodeUniform6 );
	nodeVar2 = ( nodeVarying3 + vec2<f32>( nodeConst0, ( - nodeConst0 ) ) );
	nodeVar2 = vec2<f32>( ( nodeVar2.x + ( nodeVar2.y * vec2<f32>( -1.0, 0.0 ).x ) ), ( nodeVar2.y + ( nodeVar2.x * vec2<f32>( -1.0, 0.0 ).y ) ) );
	nodeVar2 = ( nodeVar2 * vec2<f32>( 2.0, 0.25 ) );
	nodeVar3 = ( nodeVarying3 + vec2<f32>( ( nodeConst0 * 0.5 ), ( - nodeConst0 ) ) );
	nodeVar3 = vec2<f32>( ( nodeVar3.x + ( nodeVar3.y * vec2<f32>( -1.0, 0.0 ).x ) ), ( nodeVar3.y + ( nodeVar3.x * vec2<f32>( -1.0, 0.0 ).y ) ) );
	nodeVar3 = ( nodeVar3 * vec2<f32>( 5.0, 1.0 ) );
	nodeVar4 = textureSampleLevel( nodeUniform8, nodeUniform8_sampler, nodeVar2, 1.0 );
	nodeVar5 = textureSampleLevel( nodeUniform8, nodeUniform8_sampler, nodeVar3, 1.0 );

	// result

	output.color = vec4<f32>( ( ( object.nodeUniform7 * vec3<f32>( 1.2 ) ) / vec3<f32>( dot( object.nodeUniform7, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), smoothstep( 0.0, 0.1, ( ( ( ( ( ( nodeVar4.x - 0.45 ) / ( 0.7 - 0.45 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) * ( ( ( ( nodeVar5.y - 0.45 ) / ( 0.7 - 0.45 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) ) * min( smoothstep( 0.0, 0.1, nodeVarying3.y ), smoothstep( 0.0, 0.4, ( 1.0 - nodeVarying3.y ) ) ) ) ) );

	return output;

}
