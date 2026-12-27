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
@binding( 3 ) @group( 1 ) var nodeUniform11 : texture_2d<f32>;
@binding( 4 ) @group( 1 ) var nodeUniform22_sampler : sampler_comparison;
@binding( 5 ) @group( 1 ) var nodeUniform22 : texture_depth_2d;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform12 : mat3x3<f32>,
	nodeUniform14 : mat3x3<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : vec3<f32>,
	nodeUniform19 : mat4x4<f32>,
	nodeUniform20 : f32,
	nodeUniform21 : f32,
	nodeUniform23 : f32,
	nodeUniform24 : vec2<f32>,
	nodeUniform25 : f32,
	nodeUniform29 : vec3<f32>,
	nodeUniform30 : f32,
	nodeUniform31 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : f32;
var<private> DiffuseColor : vec4<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec2<u32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> nodeVar4 : f32;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> irradiance : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> nodeVar11 : vec4<f32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn35 ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

}




@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureLoad( nodeUniform0, ( vec2<i32>( ( fragCoord.xy / vec2<f32>( object.nodeUniform1 ) ) ) % vec2<i32>( 16 ) ), u32( 0u ) );
	let nodeConst0 = ( object.nodeUniform4 - render.cameraPosition );
	let nodeConst1 = ( dot( ( v_positionWorld - render.cameraPosition ), nodeConst0 ) / dot( nodeConst0, nodeConst0 ) );
	let nodeConst2 = clamp( nodeConst1, 0.0, 1.0 );

	if ( ( nodeConst1 < ( 1.0 - ( object.nodeUniform5 / length( nodeConst0 ) ) ) ) ) {

		let nodeConst3 = ( object.nodeUniform6 * ( ( nodeConst2 * 0.75 ) + 0.25 ) );
		nodeVar1 = ( 1.0 - smoothstep( ( nodeConst3 * 0.5 ), nodeConst3, distance( v_positionWorld, ( render.cameraPosition + ( nodeConst0 * vec3<f32>( nodeConst2 ) ) ) ) ) );

	} else {

		nodeVar1 = 0.0;

	}


	if ( ( ! ( ( nodeVar0.x * 0.99609375 ) >= nodeVar1 ) ) ) {

		discard;
		

	}

	DiffuseColor = vec4<f32>( object.nodeUniform7, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform8 );
	DiffuseColor.w = 1.0;
	EmissiveColor = ( object.nodeUniform9 * vec3<f32>( object.nodeUniform10 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	nodeVar3 = textureDimensions( nodeUniform11, u32( 0.0 ) );
	nodeVar2 = textureLoad( nodeUniform11, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( ( object.nodeUniform12 * vec3<f32>( vec2<f32>( ( ( dot( normalView, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform16 - render.nodeUniform17 ), 0.0 ) ).xyz ) ) * 0.5 ) + 0.5 ), 0.0 ), 1.0 ) ).xy ) * vec2<f32>( nodeVar3 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar3 - vec2<u32>( 1, 1 ) ) ) ), u32( 0.0 ) );
	shadowPositionWorld = v_positionWorld;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst4 = ( render.nodeUniform19 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform20 ) ) ), 1.0 ) );
	let nodeConst5 = ( nodeConst4.xyz / vec3<f32>( nodeConst4.w ) );
	let nodeConst6 = vec3<f32>( nodeConst5.x, ( 1.0 - nodeConst5.y ), ( nodeConst5.z + render.nodeUniform21 ) );

	if ( ( ( ( ( ( nodeConst6.x >= 0.0 ) && ( nodeConst6.x <= 1.0 ) ) && ( nodeConst6.y >= 0.0 ) ) && ( nodeConst6.y <= 1.0 ) ) && ( nodeConst6.z <= 1.0 ) ) ) {

		let nodeConst7 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst8 = ( vec2<f32>( render.nodeUniform23 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform24 ) );
		let nodeConst9 = ( nodeConst6.xy + ( fn35( 0, 5, nodeConst7 ) * nodeConst8 ) );
		nodeVar5 = textureSampleCompare( nodeUniform22, nodeUniform22_sampler, nodeConst9, nodeConst6.z );
		let nodeConst10 = ( nodeConst6.xy + ( fn35( 1, 5, nodeConst7 ) * nodeConst8 ) );
		nodeVar6 = textureSampleCompare( nodeUniform22, nodeUniform22_sampler, nodeConst10, nodeConst6.z );
		let nodeConst11 = ( nodeConst6.xy + ( fn35( 2, 5, nodeConst7 ) * nodeConst8 ) );
		nodeVar7 = textureSampleCompare( nodeUniform22, nodeUniform22_sampler, nodeConst11, nodeConst6.z );
		let nodeConst12 = ( nodeConst6.xy + ( fn35( 3, 5, nodeConst7 ) * nodeConst8 ) );
		nodeVar8 = textureSampleCompare( nodeUniform22, nodeUniform22_sampler, nodeConst12, nodeConst6.z );
		let nodeConst13 = ( nodeConst6.xy + ( fn35( 4, 5, nodeConst7 ) * nodeConst8 ) );
		nodeVar9 = textureSampleCompare( nodeUniform22, nodeUniform22_sampler, nodeConst13, nodeConst6.z );
		nodeVar4 = ( ( ( ( ( nodeVar5 + nodeVar6 ) + nodeVar7 ) + nodeVar8 ) + nodeVar9 ) * 0.2 );

	} else {

		nodeVar4 = 1.0;

	}

	nodeVar10 = mix( 1.0, nodeVar4, render.nodeUniform25 );
	directDiffuse = ( directDiffuse + ( ( vec3<f32>( nodeVar2.x ) * ( render.nodeUniform18 * vec3<f32>( nodeVar10 ) ) ) * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = ( irradiance + mix( render.nodeUniform26, render.nodeUniform27, ( ( dot( normalWorld, normalize( render.nodeUniform28 ) ) * 0.5 ) + 0.5 ) ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	Output = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	nodeVar11 = vec4<f32>( mix( Output.xyz, render.nodeUniform29, smoothstep( render.nodeUniform30, render.nodeUniform31, ( - v_positionView.z ) ) ), Output.w );
	let nodeConst14 = nodeVar11;
	Output = nodeConst14;

	// result

	output.color = nodeConst14;

	return output;

}
