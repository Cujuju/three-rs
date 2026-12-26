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
@binding( 0 ) @group( 1 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform0 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform5_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform5 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform9 : texture_2d<f32>;
@binding( 8 ) @group( 1 ) var nodeUniform12 : texture_depth_2d;
@binding( 9 ) @group( 1 ) var nodeUniform16_sampler : sampler;
@binding( 10 ) @group( 1 ) var nodeUniform16 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat3x3<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : vec3<f32>,
	nodeUniform8 : mat4x4<f32>,
	nodeUniform15 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform18 : f32
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform13 : vec2<f32>,
	cameraNear : f32,
	cameraFar : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec2<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : vec2<u32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec2<u32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec4<f32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}



@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) v_positionView : vec3<f32>,
	@location( 2 ) nodeVarying4 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, ( object.nodeUniform1 * vec3<f32>( nodeVarying4, 1.0 ) ).xy );
	var nodeVar1 : vec2<f32> = ( ( nodeVar0.xy * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) );
	nodeVar1.x = ( nodeVar1.x * -1.0 );
	nodeVar2 = textureSample( nodeUniform2, nodeUniform2_sampler, ( ( nodeVarying4 * vec2<f32>( object.nodeUniform3 ) ) + ( nodeVar1 * vec2<f32>( object.nodeUniform4.x ) ) ) );
	nodeVar3 = textureSample( nodeUniform5, nodeUniform5_sampler, ( ( nodeVarying4 * vec2<f32>( object.nodeUniform3 ) ) + ( nodeVar1 * vec2<f32>( object.nodeUniform4.y ) ) ) );
	let nodeConst0 = mix( nodeVar2, nodeVar3, ( abs( ( object.nodeUniform4.z - object.nodeUniform4.x ) ) / object.nodeUniform4.z ) );
	let nodeConst1 = normalize( vec3<f32>( ( ( nodeConst0.x * 2.0 ) - 1.0 ), nodeConst0.z, ( ( nodeConst0.y * 2.0 ) - 1.0 ) ) );
	let nodeConst2 = vec2<f32>( render.cameraViewMatrix[ 0u ].x, render.cameraViewMatrix[ 2u ].x );
	let nodeConst3 = ( render.cameraPosition - v_positionWorld );
	let nodeConst4 = dot( nodeConst3, nodeConst3 );
	let nodeConst5 = inverseSqrt( nodeConst4 );
	nodeVar4 = ( vec2<f32>( ( ( nodeConst1.x * nodeConst2.x ) + ( nodeConst1.z * nodeConst2.y ) ), ( ( nodeConst1.z * nodeConst2.x ) - ( nodeConst1.x * nodeConst2.y ) ) ) * vec2<f32>( ( 0.05 / ( 1.0 + ( ( nodeConst4 * nodeConst5 ) * 0.02 ) ) ) ) );
	let nodeConst6 = ( fragCoord.xy / render.nodeUniform13 );
	let nodeConst7 = ( nodeConst6 - nodeVar4 );
	nodeVar7 = textureDimensions( nodeUniform12, u32( 0 ) );
	nodeVar6 = textureLoad( nodeUniform12, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst7 ) * vec2<f32>( nodeVar7 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar7 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );

	if ( ( ( ( ( ( ( render.cameraNear * render.cameraFar ) / ( ( ( render.cameraFar - render.cameraNear ) * nodeVar6 ) - render.cameraFar ) ) + render.cameraNear ) / ( render.cameraNear - render.cameraFar ) ) - ( ( v_positionView.z + render.cameraNear ) / ( render.cameraNear - render.cameraFar ) ) ) < 0.0 ) ) {

		nodeVar5 = nodeConst6;

	} else {

		nodeVar5 = nodeConst7;

	}

	nodeVar9 = textureDimensions( nodeUniform9, u32( 0 ) );
	nodeVar8 = textureLoad( nodeUniform9, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVar5 ) * vec2<f32>( nodeVar9 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar9 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	nodeVar10 = nodeConst6;
	nodeVar11 = textureSample( nodeUniform16, nodeUniform16_sampler, ( vec2<f32>( 1.0 - nodeVar10.x, nodeVar10.y ) + vec2<f32>( ( - nodeVar4.x ), nodeVar4.y ) ) );
	let nodeConst8 = ( 1.0 - max( dot( ( nodeConst3 * vec3<f32>( nodeConst5 ) ), nodeConst1 ), 0.0 ) );
	let nodeConst9 = ( nodeConst8 * nodeConst8 );
	DiffuseColor = vec4<f32>( mix( ( nodeVar8.xyz * object.nodeUniform15 ), nodeVar11.xyz, ( ( ( ( nodeConst9 * nodeConst9 ) * nodeConst8 ) * ( 1.0 - object.nodeUniform17 ) ) + object.nodeUniform17 ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform18 );

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
