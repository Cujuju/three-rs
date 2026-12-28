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
@binding( 1 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;

struct renderStruct {
	nodeUniform0 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform6 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec2<f32>;
var<private> nodeVar6 : vec2<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : f32;

// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = ( nodeVarying3 - vec2<f32>( 0.5 ) );
	nodeVar1 = vec2<f32>( ( ( atan2( nodeVar0.y, nodeVar0.x ) + 3.141592653589793 ) / 6.283185307179586 ), length( nodeVar0 ) );
	nodeVar1 = ( nodeVar1 * vec2<f32>( 0.5, 0.5 ) );
	let nodeConst0 = ( render.nodeUniform0 * object.nodeUniform1 );
	nodeVar1.x = ( nodeVar1.x + nodeConst0 );
	nodeVar1.y = ( nodeVar1.y + nodeConst0 );
	var nodeVar2 : vec2<f32> = nodeVar1;
	nodeVar2 = vec2<f32>( ( nodeVar2.x + ( nodeVar2.y * vec2<f32>( -1.0, 0.0 ).x ) ), ( nodeVar2.y + ( nodeVar2.x * vec2<f32>( -1.0, 0.0 ).y ) ) );
	nodeVar2 = ( nodeVar2 * vec2<f32>( 4.0, 1.0 ) );
	nodeVar3 = ( nodeVarying3 - vec2<f32>( 0.5 ) );
	nodeVar4 = vec2<f32>( ( ( atan2( nodeVar3.y, nodeVar3.x ) + 3.141592653589793 ) / 6.283185307179586 ), length( nodeVar3 ) );
	nodeVar4 = ( nodeVar4 * vec2<f32>( 2.0, 8.0 ) );
	nodeVar4.x = ( nodeVar4.x + ( nodeConst0 * 2.0 ) );
	nodeVar4.y = ( nodeVar4.y + ( nodeConst0 * 8.0 ) );
	var nodeVar5 : vec2<f32> = nodeVar4;
	nodeVar5 = vec2<f32>( ( nodeVar5.x + ( nodeVar5.y * vec2<f32>( -0.25, 0.0 ).x ) ), ( nodeVar5.y + ( nodeVar5.x * vec2<f32>( -0.25, 0.0 ).y ) ) );
	nodeVar5 = ( nodeVar5 * vec2<f32>( 2.0, 0.25 ) );
	nodeVar6 = ( nodeVarying3 - vec2<f32>( 0.5 ) );
	nodeVar7 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeVar2, 1.0 );
	nodeVar8 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeVar5, 1.0 );
	nodeVar9 = ( ( ( ( ( ( nodeVar7.x - 0.45 ) / ( 0.7 - 0.45 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) * ( ( ( ( nodeVar8.z - 0.45 ) / ( 0.7 - 0.45 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) ) * min( smoothstep( 0.5, 0.9, ( 1.0 - length( nodeVar6 ) ) ), smoothstep( 0.0, 0.2, length( nodeVar6 ) ) ) );

	// result

	output.color = vec4<f32>( ( ( object.nodeUniform3 * vec3<f32>( step( 0.2, nodeVar9 ) ) ) * vec3<f32>( 3.0 ) ), smoothstep( 0.0, 0.01, nodeVar9 ) );

	return output;

}
