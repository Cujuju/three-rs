// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : vec4<f32>,
	
};
var<private> output : OutputType;

// uniforms
@binding( 1 ) @group( 1 ) var nodeUniform1_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform1 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform4_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform8 : texture_2d<f32>;
@binding( 6 ) @group( 1 ) var nodeUniform11 : texture_depth_2d;
@binding( 7 ) @group( 1 ) var nodeUniform15_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform15 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec2<f32>,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform7 : mat4x4<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform16 : f32,
	nodeUniform17 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform12 : vec2<f32>,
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
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec2<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec2<u32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec2<u32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> Output : vec4<f32>;
var<private> EmissiveColor : vec3<f32>;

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
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	var nodeVar0 : vec2<f32> = vec2<f32>( object.nodeUniform0.x, object.nodeUniform0.y );
	nodeVar0.x = ( nodeVar0.x * -1.0 );
	nodeVar1 = textureSample( nodeUniform1, nodeUniform1_sampler, ( ( nodeVarying4 * vec2<f32>( object.nodeUniform2 ) ) + ( nodeVar0 * vec2<f32>( object.nodeUniform3.x ) ) ) );
	nodeVar2 = textureSample( nodeUniform4, nodeUniform4_sampler, ( ( nodeVarying4 * vec2<f32>( object.nodeUniform2 ) ) + ( nodeVar0 * vec2<f32>( object.nodeUniform3.y ) ) ) );
	let nodeConst0 = mix( nodeVar1, nodeVar2, ( abs( ( object.nodeUniform3.z - object.nodeUniform3.x ) ) / object.nodeUniform3.z ) );
	let nodeConst1 = normalize( vec3<f32>( ( ( nodeConst0.x * 2.0 ) - 1.0 ), nodeConst0.z, ( ( nodeConst0.y * 2.0 ) - 1.0 ) ) );
	let nodeConst2 = vec2<f32>( render.cameraViewMatrix[ 0u ].x, render.cameraViewMatrix[ 2u ].x );
	let nodeConst3 = ( render.cameraPosition - v_positionWorld );
	let nodeConst4 = dot( nodeConst3, nodeConst3 );
	let nodeConst5 = inverseSqrt( nodeConst4 );
	nodeVar3 = ( vec2<f32>( ( ( nodeConst1.x * nodeConst2.x ) + ( nodeConst1.z * nodeConst2.y ) ), ( ( nodeConst1.z * nodeConst2.x ) - ( nodeConst1.x * nodeConst2.y ) ) ) * vec2<f32>( ( 0.05 / ( 1.0 + ( ( nodeConst4 * nodeConst5 ) * 0.02 ) ) ) ) );
	let nodeConst6 = ( fragCoord.xy / render.nodeUniform12 );
	let nodeConst7 = ( nodeConst6 - nodeVar3 );
	nodeVar6 = textureDimensions( nodeUniform11, u32( 0 ) );
	nodeVar5 = textureLoad( nodeUniform11, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst7 ) * vec2<f32>( nodeVar6 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar6 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );

	if ( ( ( ( ( ( ( render.cameraNear * render.cameraFar ) / ( ( ( render.cameraFar - render.cameraNear ) * nodeVar5 ) - render.cameraFar ) ) + render.cameraNear ) / ( render.cameraNear - render.cameraFar ) ) - ( ( v_positionView.z + render.cameraNear ) / ( render.cameraNear - render.cameraFar ) ) ) < 0.0 ) ) {

		nodeVar4 = nodeConst6;

	} else {

		nodeVar4 = nodeConst7;

	}

	nodeVar8 = textureDimensions( nodeUniform8, u32( 0 ) );
	nodeVar7 = textureLoad( nodeUniform8, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVar4 ) * vec2<f32>( nodeVar8 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar8 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	nodeVar9 = nodeConst6;
	nodeVar10 = textureSample( nodeUniform15, nodeUniform15_sampler, ( vec2<f32>( 1.0 - nodeVar9.x, nodeVar9.y ) + vec2<f32>( ( - nodeVar3.x ), nodeVar3.y ) ) );
	let nodeConst8 = ( 1.0 - max( dot( ( nodeConst3 * vec3<f32>( nodeConst5 ) ), nodeConst1 ), 0.0 ) );
	let nodeConst9 = ( nodeConst8 * nodeConst8 );
	DiffuseColor = vec4<f32>( mix( ( nodeVar7.xyz * object.nodeUniform14 ), nodeVar10.xyz, ( ( ( ( nodeConst9 * nodeConst9 ) * nodeConst8 ) * ( 1.0 - object.nodeUniform16 ) ) + object.nodeUniform16 ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform17 );
	Output = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	output.m0 = Output;
	output.m1 = vec4<f32>( EmissiveColor, 1.0 );

	// result

	return output;

}
