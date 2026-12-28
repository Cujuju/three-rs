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
@binding( 3 ) @group( 1 ) var nodeUniform5 : texture_depth_2d;

struct renderStruct {
	nodeUniform3 : vec2<f32>,
	nodeUniform1 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform12 : vec3<f32>,
	nodeUniform15 : vec3<f32>,
	nodeUniform11 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform16 : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform4 : f32,
	nodeUniform6 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform13 : mat3x3<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec2<u32>;
var<private> nodeVar7 : f32;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn44 ( color : vec3<f32>, adjustment : f32 ) -> vec3<f32> {

	

	let nodeConst0 = cos( adjustment );

	return max( ( ( color * vec3<f32>( nodeConst0 ) ) + ( ( cross( vec3<f32>( 0.57735, 0.57735, 0.57735 ), color ) * vec3<f32>( sin( adjustment ) ) ) + ( vec3<f32>( 0.57735, 0.57735, 0.57735 ) * vec3<f32>( ( dot( vec3<f32>( 0.57735, 0.57735, 0.57735 ), color ) * ( 1.0 - nodeConst0 ) ) ) ) ) ), vec3<f32>( 0.0 ) );

}


fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
fn fn0 ( uv : vec2<f32> ) -> f32 {

	


	return fract( ( sin( tsl_mod_float( dot( uv, vec2<f32>( 12.9898, 78.233 ) ), 3.141592653589793 ) ) * 43758.5453 ) );

}


fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn3 ( color : vec4<f32> ) -> vec4<f32> {

	


	return vec4<f32>( ( color.xyz * vec3<f32>( color.w ) ), color.w );

}


fn fn4 ( color : vec4<f32> ) -> vec4<f32> {

	var nodeVar0 : vec4<f32>;


	if ( ( color.w == 0.0 ) ) {

		nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

	} else {

		nodeVar0 = vec4<f32>( ( color.xyz / vec3<f32>( color.w ) ), color.w );

	}


	return nodeVar0;

}


fn fn54 ( lightDistance : f32, cutoffDistance : f32, decayExponent : f32 ) -> f32 {

	var nodeVar0 : f32;


	if ( ( cutoffDistance > 0.0 ) ) {

		let nodeConst0 = ( 1.0 / max( pow( lightDistance, decayExponent ), 0.01 ) );
		let nodeConst1 = ( lightDistance / cutoffDistance );
		let nodeConst2 = clamp( ( 1.0 - ( ( ( nodeConst1 * nodeConst1 ) * nodeConst1 ) * nodeConst1 ) ), 0.0, 1.0 );
		nodeVar0 = ( nodeConst0 * ( nodeConst2 * nodeConst2 ) );

	} else {

		let nodeConst0 = ( 1.0 / max( pow( lightDistance, decayExponent ), 0.01 ) );
		nodeVar0 = nodeConst0;

	}


	return nodeVar0;

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionView : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	var nodeVar0 : f32 = length( ( v_positionWorld.xz * vec2<f32>( 0.1 ) ) );
	nodeVar0 = fract( ( ( nodeVar0 * 5.0 ) - fract( ( render.nodeUniform1 * 0.5 ) ) ) );
	let nodeConst0 = ( nodeVar0 - 0.5 );
	let nodeConst1 = fn44( ( ( ( ( mix( vec3<f32>( 0.174647403645279, 0.6038273388475408, 0.9046611743890203 ), vec3<f32>( 0.21223075740342198, 0.0, 0.5583403896257968 ), clamp( ( distance( v_positionWorld.xz, vec2<f32>( 0.0 ) ) / 10.0 ), 0.0, 1.0 ) ) * vec3<f32>( pow( ( 0.5 / abs( nodeConst0 ) ), 0.8 ) ) ) * vec3<f32>( 0.01 ) ) * vec3<f32>( max( ( 0.8 - abs( nodeConst0 ) ), 0.0 ) ) ) * vec3<f32>( max( ( 1.0 - ( v_positionWorld.y * 0.7 ) ), 0.0 ) ) ), render.nodeUniform1 );
	nodeVar1 = ( fragCoord.xy / render.nodeUniform3 );
	let nodeConst2 = vec2<f32>( 1.0 - nodeVar1.x, nodeVar1.y );
	nodeVar2 = textureSample( nodeUniform2, nodeUniform2_sampler, nodeConst2 );
	var nodeVar3 : vec4<f32> = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

	for ( var i : f32 = 0.0; i < 40.0; i += 1. ) {

		let nodeConst3 = ( ( i / 40.0 ) * 6.283185307179586 );
		let nodeConst4 = mix( 0.01, 0.1, object.nodeUniform4 );
		let nodeConst5 = ( nodeConst2 + ( ( vec2<f32>( cos( nodeConst3 ), sin( nodeConst3 ) ) * vec2<f32>( ( fn0( vec2<f32>( i, ( nodeConst2.x + nodeConst2.y ) ) ) + nodeConst4 ) ) ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar4 = textureSample( nodeUniform2, nodeUniform2_sampler, nodeConst5 );
		nodeVar6 = textureDimensions( nodeUniform5, u32( 0 ) );
		nodeVar5 = textureLoad( nodeUniform5, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst5 ) * vec2<f32>( nodeVar6 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar6 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		nodeVar3 = ( nodeVar3 + fn3( vec4<f32>( nodeVar4.xyz, ( nodeVar4.w * nodeVar5 ) ) ) );

	}

	nodeVar3 = ( nodeVar3 / vec4<f32>( 40.0 ) );
	let nodeConst6 = fn4( nodeVar3 );
	nodeVar6 = textureDimensions( nodeUniform5, u32( 0 ) );
	nodeVar7 = textureLoad( nodeUniform5, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst2 ) * vec2<f32>( nodeVar6 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar6 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	DiffuseColor = vec4<f32>( ( nodeConst1 + ( mix( nodeVar2.xyz, nodeConst6.xyz, ( ( ( clamp( ( ( ( nodeConst6.w * nodeVar7 ) - 0.0 ) / ( mix( 0.3, 0.03, object.nodeUniform6 ) - 0.0 ) ), 0.0, 1.0 ) * ( 1.0 - 0.0 ) ) + 0.0 ) * min( ( object.nodeUniform6 * 2.0 ), 1.0 ) ) ) * vec3<f32>( 0.1 ) ) ), ( 1.0 - smoothstep( 7.0, 25.0, ( - v_positionView.z ) ) ) );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform8 );
	EmissiveColor = ( object.nodeUniform9 * vec3<f32>( object.nodeUniform10 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	irradiance = ( irradiance + mix( render.nodeUniform11, render.nodeUniform12, ( ( dot( normalWorld, normalize( render.nodeUniform15 ) ) * 0.5 ) + 0.5 ) ) );
	let nodeConst7 = ( render.nodeUniform16 - v_positionView );
	directDiffuse = ( directDiffuse + ( ( vec3<f32>( clamp( dot( normalView, normalize( nodeConst7 ) ), 0.0, 1.0 ) ) * ( ( nodeConst1 * vec3<f32>( 50.0 ) ) * vec3<f32>( fn54( length( nodeConst7 ), render.nodeUniform17, render.nodeUniform18 ) ) ) ) * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
