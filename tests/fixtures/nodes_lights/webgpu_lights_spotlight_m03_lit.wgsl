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
@binding( 1 ) @group( 1 ) var nodeUniform16_sampler : sampler_comparison;
@binding( 2 ) @group( 1 ) var nodeUniform16 : texture_depth_2d;
@binding( 3 ) @group( 1 ) var nodeUniform26_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform26 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform7 : mat3x3<f32>,
	nodeUniform11 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform5 : vec3<f32>,
	nodeUniform9 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform20 : f32,
	nodeUniform21 : f32,
	nodeUniform24 : f32,
	nodeUniform25 : f32,
	nodeUniform13 : vec3<f32>,
	nodeUniform22 : vec3<f32>,
	nodeUniform23 : vec3<f32>,
	nodeUniform12 : mat4x4<f32>,
	nodeUniform10 : vec3<f32>,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : vec2<f32>,
	nodeUniform19 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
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
var<private> nodeVar0 : vec4<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn35 ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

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

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	EmissiveColor = ( object.nodeUniform2 * vec3<f32>( object.nodeUniform3 ) );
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
	irradiance = ( irradiance + mix( render.nodeUniform4, render.nodeUniform5, ( ( dot( normalWorld, normalize( render.nodeUniform9 ) ) * 0.5 ) + 0.5 ) ) );
	let nodeConst0 = ( render.nodeUniform10 - v_positionView );
	let nodeConst1 = normalize( nodeConst0 );
	let nodeConst2 = ( render.nodeUniform12 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst3 = ( nodeConst2.xyz / vec3<f32>( nodeConst2.w ) );

	if ( all( ( abs( ( ( nodeConst3 * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ) ) < vec3<f32>( 1.0 ) ) ) ) {

		shadowPositionWorld = v_positionWorld;
		let nodeConst4 = ( render.nodeUniform12 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform14 ) ) ), 1.0 ) );
		let nodeConst5 = ( nodeConst4.xyz / vec3<f32>( nodeConst4.w ) );
		let nodeConst6 = vec3<f32>( nodeConst5.x, ( 1.0 - nodeConst5.y ), ( nodeConst5.z + render.nodeUniform15 ) );

		if ( ( ( ( ( ( nodeConst6.x >= 0.0 ) && ( nodeConst6.x <= 1.0 ) ) && ( nodeConst6.y >= 0.0 ) ) && ( nodeConst6.y <= 1.0 ) ) && ( nodeConst6.z <= 1.0 ) ) ) {

			let nodeConst7 = ( fn33( fragCoord.xy ) * 6.28318530718 );
			let nodeConst8 = ( vec2<f32>( render.nodeUniform17 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform18 ) );
			let nodeConst9 = ( nodeConst6.xy + ( fn35( 0, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar2 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst9, nodeConst6.z );
			let nodeConst10 = ( nodeConst6.xy + ( fn35( 1, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar3 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst10, nodeConst6.z );
			let nodeConst11 = ( nodeConst6.xy + ( fn35( 2, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar4 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst11, nodeConst6.z );
			let nodeConst12 = ( nodeConst6.xy + ( fn35( 3, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar5 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst12, nodeConst6.z );
			let nodeConst13 = ( nodeConst6.xy + ( fn35( 4, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar6 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst13, nodeConst6.z );
			nodeVar1 = ( ( ( ( ( nodeVar2 + nodeVar3 ) + nodeVar4 ) + nodeVar5 ) + nodeVar6 ) * 0.2 );

		} else {

			nodeVar1 = 1.0;

		}

		nodeVar7 = mix( 1.0, nodeVar1, render.nodeUniform19 );
		let nodeConst14 = ( ( ( render.nodeUniform13 * vec3<f32>( nodeVar7 ) ) * vec3<f32>( smoothstep( render.nodeUniform20, render.nodeUniform21, dot( nodeConst1, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform22 - render.nodeUniform23 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( fn54( length( nodeConst0 ), render.nodeUniform24, render.nodeUniform25 ) ) );
		nodeVar8 = textureSample( nodeUniform26, nodeUniform26_sampler, nodeConst3.xy );
		nodeVar0 = ( vec4<f32>( nodeConst14, 1.0 ) * nodeVar8 );

	} else {

		shadowPositionWorld = v_positionWorld;
		let nodeConst4 = ( render.nodeUniform12 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform14 ) ) ), 1.0 ) );
		let nodeConst5 = ( nodeConst4.xyz / vec3<f32>( nodeConst4.w ) );
		let nodeConst6 = vec3<f32>( nodeConst5.x, ( 1.0 - nodeConst5.y ), ( nodeConst5.z + render.nodeUniform15 ) );

		if ( ( ( ( ( ( nodeConst6.x >= 0.0 ) && ( nodeConst6.x <= 1.0 ) ) && ( nodeConst6.y >= 0.0 ) ) && ( nodeConst6.y <= 1.0 ) ) && ( nodeConst6.z <= 1.0 ) ) ) {

			let nodeConst7 = ( fn33( fragCoord.xy ) * 6.28318530718 );
			let nodeConst8 = ( vec2<f32>( render.nodeUniform17 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform18 ) );
			let nodeConst9 = ( nodeConst6.xy + ( fn35( 0, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar2 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst9, nodeConst6.z );
			let nodeConst10 = ( nodeConst6.xy + ( fn35( 1, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar3 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst10, nodeConst6.z );
			let nodeConst11 = ( nodeConst6.xy + ( fn35( 2, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar4 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst11, nodeConst6.z );
			let nodeConst12 = ( nodeConst6.xy + ( fn35( 3, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar5 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst12, nodeConst6.z );
			let nodeConst13 = ( nodeConst6.xy + ( fn35( 4, 5, nodeConst7 ) * nodeConst8 ) );
			nodeVar6 = textureSampleCompare( nodeUniform16, nodeUniform16_sampler, nodeConst13, nodeConst6.z );
			nodeVar9 = ( ( ( ( ( nodeVar2 + nodeVar3 ) + nodeVar4 ) + nodeVar5 ) + nodeVar6 ) * 0.2 );

		} else {

			nodeVar9 = 1.0;

		}

		nodeVar7 = mix( 1.0, nodeVar9, render.nodeUniform19 );
		let nodeConst14 = ( ( ( render.nodeUniform13 * vec3<f32>( nodeVar7 ) ) * vec3<f32>( smoothstep( render.nodeUniform20, render.nodeUniform21, dot( nodeConst1, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform22 - render.nodeUniform23 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( fn54( length( nodeConst0 ), render.nodeUniform24, render.nodeUniform25 ) ) );
		nodeVar0 = vec4<f32>( nodeConst14, 1.0 );

	}

	directDiffuse = ( vec4<f32>( directDiffuse, 1.0 ) + ( ( vec4<f32>( clamp( dot( normalView, nodeConst1 ), 0.0, 1.0 ) ) * nodeVar0 ) * vec4<f32>( ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ), 1.0 ) ) ).xyz;
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
