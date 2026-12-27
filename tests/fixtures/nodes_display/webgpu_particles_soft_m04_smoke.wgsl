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
@binding( 0 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform11 : texture_depth_multisampled_2d;

struct renderStruct {
	nodeUniform12 : vec2<f32>,
	cameraNear : f32,
	cameraFar : f32,
	nodeUniform1 : f32,
	nodeUniform3 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform0 : u32,
	nodeUniform4 : u32,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : f32,
	nodeUniform8 : vec2<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec2<u32>;
var<private> Output : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;

// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}


fn fn24 ( uv : vec2<f32>, rotation : f32, center : vec2<f32> ) -> vec2<f32> {

	

	let nodeConst0 = cos( rotation );
	let nodeConst1 = sin( rotation );

	return ( ( mat2x2<f32>( nodeConst0, nodeConst1, ( - nodeConst1 ), nodeConst0 ) * ( uv - center ) ) + center );

}


fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn142 ( value : f32, power : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;

	let nodeConst0 = ( value > 0.5 );

	if ( nodeConst0 ) {

		nodeVar0 = ( 1.0 - value );

	} else {

		nodeVar0 = value;

	}

	let nodeConst1 = nodeVar0;
	let nodeConst2 = ( pow( clamp( ( nodeConst1 * 2.0 ), 0.0, 1.0 ), power ) * 0.5 );

	if ( nodeConst0 ) {

		nodeVar1 = ( 1.0 - nodeConst2 );

	} else {

		nodeVar1 = nodeConst2;

	}


	return nodeVar1;

}




@fragment
fn main( @location( 0 ) positionLocal : vec3<f32>,
	@location( 1 ) v_positionView : vec4<f32>,
	@location( 2 ) nodeVarying3 : vec2<f32>,
	@location( 3 ) @interpolate(flat, either) nodeVarying4 : u32,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( mix( vec3<f32>( 0.158960835050774, 0.158960835050774, 0.158960835050774 ), vec3<f32>( 0.02955683443236377, 0.02955683443236377, 0.02955683443236377 ), clamp( ( positionLocal.y * 0.1 ), 0.0, 1.0 ) ), 1.0 );
	let nodeConst3 = ( ( render.nodeUniform3 + 20.0 ) * 0.2 );
	let nodeConst4 = ( ( nodeVarying4 * 4u ) + ( object.nodeUniform4 ^ 2445500225u ) );
	nodeVar0 = textureSample( nodeUniform2, nodeUniform2_sampler, fn24( nodeVarying3, ( nodeConst3 * mix( vec4<f32>( 0.1, 0.1, 0.1, 0.1 ), vec4<f32>( 2.0, 2.0, 2.0, 2.0 ), vec4<f32>( fn5( nodeConst4 ), fn5( ( nodeConst4 + 1u ) ), fn5( ( nodeConst4 + 2u ) ), fn5( ( nodeConst4 + 3u ) ) ) ).x ), vec2<f32>( 0.5, 0.5 ) ) );
	let nodeConst5 = ( ( nodeVarying4 * 4u ) + ( object.nodeUniform4 ^ 0u ) );
	let nodeConst6 = ( tsl_mod_float( ( nodeConst3 * mix( vec4<f32>( 0.1, 0.1, 0.1, 0.1 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst5 ), fn5( ( nodeConst5 + 1u ) ), fn5( ( nodeConst5 + 2u ) ), fn5( ( nodeConst5 + 3u ) ) ) ).x ), 1.0 ) / mix( vec4<f32>( 0.1, 0.1, 0.1, 0.1 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst5 ), fn5( ( nodeConst5 + 1u ) ), fn5( ( nodeConst5 + 2u ) ), fn5( ( nodeConst5 + 3u ) ) ) ).x );
	let nodeConst7 = ( nodeVar0.w * ( smoothstep( 0.0, 0.3, nodeConst6 ) * smoothstep( 1.0, 0.7, nodeConst6 ) ) );
	nodeVar2 = textureDimensions( nodeUniform11 );
	nodeVar1 = textureLoad( nodeUniform11, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( ( fragCoord.xy / render.nodeUniform12 ) ) * vec2<f32>( nodeVar2 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar2 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst13 = ( ( render.cameraNear * render.cameraFar ) / ( ( ( render.cameraFar - render.cameraNear ) * nodeVar1 ) - render.cameraFar ) );
	DiffuseColor.w = ( DiffuseColor.w * mix( nodeConst7, ( nodeConst7 * fn142( clamp( ( ( v_positionView.xyz.z - nodeConst13 ) / object.nodeUniform13 ), 0.0, 1.0 ), object.nodeUniform14 ) ), object.nodeUniform15 ) );
	Output = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	let nodeConst14 = ( - v_positionView.xyz.z );
	nodeVar3 = vec4<f32>( mix( Output.xyz, render.nodeUniform16, ( 1.0 - exp( ( - ( ( ( render.nodeUniform17 * render.nodeUniform17 ) * nodeConst14 ) * nodeConst14 ) ) ) ) ), Output.w );
	let nodeConst15 = nodeVar3;
	Output = nodeConst15;

	// result

	output.color = nodeConst15;

	return output;

}
