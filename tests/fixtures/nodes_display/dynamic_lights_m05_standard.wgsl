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

struct nodeUniform16Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 1 ) @group( 0 )
var<uniform> nodeUniform16 : nodeUniform16Struct;

struct nodeUniform17Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 2 ) @group( 0 )
var<uniform> nodeUniform17 : nodeUniform17Struct;

struct nodeUniform18Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 3 ) @group( 0 )
var<uniform> nodeUniform18 : nodeUniform18Struct;

struct nodeUniform20Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 4 ) @group( 0 )
var<uniform> nodeUniform20 : nodeUniform20Struct;

struct nodeUniform21Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 5 ) @group( 0 )
var<uniform> nodeUniform21 : nodeUniform21Struct;

struct nodeUniform22Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 6 ) @group( 0 )
var<uniform> nodeUniform22 : nodeUniform22Struct;

struct nodeUniform23Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 7 ) @group( 0 )
var<uniform> nodeUniform23 : nodeUniform23Struct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform7 : f32,
	nodeUniform9 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform15 : i32,
	nodeUniform19 : i32,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform10 : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Metalness : f32;
var<private> Roughness : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> SpecularColor : vec3<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> dynSpotDiffuse : vec3<f32>;
var<private> dynSpotSpecular : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn126 ( specularColor : vec3<f32>, specularF90 : f32, dfg : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( ( specularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( specularF90 * dfg.y ) ) );
	let nodeConst1 = ( specularColor + ( ( vec3<f32>( 1.0 ) - specularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst2 = ( 1.0 - ( dfg.x + dfg.y ) );

	return ( nodeConst0 + ( ( ( nodeConst0 * nodeConst1 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst2 ) * nodeConst1 ) ) ) * vec3<f32>( nodeConst2 ) ) );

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


fn fn120 ( alpha : f32, dotNL : f32, dotNV : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );

	return ( 0.5 / max( ( ( dotNL * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNV * dotNV ) ) ) ) ) + ( dotNV * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNL * dotNL ) ) ) ) ) ), 0.000001 ) );

}


fn fn122 ( alpha : f32, dotNH : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );
	let nodeConst1 = ( 1.0 - ( ( dotNH * dotNH ) * ( 1.0 - nodeConst0 ) ) );

	return ( ( nodeConst0 / ( nodeConst1 * nodeConst1 ) ) * 0.3183098861837907 );

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	Metalness = object.nodeUniform2;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst0 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( object.nodeUniform3, 0.045 ) + max( max( nodeConst0.x, nodeConst0.y ), nodeConst0.z ) ), 1.0 );
	SpecularColor = vec3<f32>( 0.04, 0.04, 0.04 );
	SpecularColorBlended = mix( vec3<f32>( 0.04, 0.04, 0.04 ), DiffuseColor.xyz, Metalness );
	SpecularF90 = 1.0;
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform2 ) ) );
	EmissiveColor = ( object.nodeUniform6 * vec3<f32>( object.nodeUniform7 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	var nodeVar0 : vec3<f32> = positionViewDirection;
	let nodeConst1 = vec2<f32>( Roughness, clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) );
	nodeVar1 = textureSampleLevel( nodeUniform8, nodeUniform8_sampler, nodeConst1, 0.0 ).xy;
	let dfg = nodeVar1;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	var nodeVar2 : vec3<f32> = v_positionView;
	let nodeConst2 = ( render.nodeUniform10 - nodeVar2 );
	let nodeConst3 = normalize( nodeConst2 );
	nodeVar3 = ( vec3<f32>( clamp( dot( normalView, nodeConst3 ), 0.0, 1.0 ) ) * ( render.nodeUniform11 * vec3<f32>( fn54( length( nodeConst2 ), render.nodeUniform12, render.nodeUniform13 ) ) ) );
	let nodeConst4 = clamp( dot( nodeVar0, normalize( ( nodeConst3 + nodeVar0 ) ) ), 0.0, 1.0 );
	let nodeConst5 = exp2( ( ( ( nodeConst4 * -5.55473 ) - 6.98316 ) * nodeConst4 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar3 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst5 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst5 ) ) ) ) ) );
	let nodeConst6 = normalize( ( nodeConst3 + nodeVar0 ) );
	let nodeConst7 = clamp( dot( nodeVar0, nodeConst6 ), 0.0, 1.0 );
	let nodeConst8 = exp2( ( ( ( nodeConst7 * -5.55473 ) - 6.98316 ) * nodeConst7 ) );
	let nodeConst9 = max( Roughness, 0.045 );
	let nodeConst10 = ( nodeConst9 * nodeConst9 );
	directSpecular = ( directSpecular + ( ( nodeVar3 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst8 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst8 ) ) ) * vec3<f32>( fn120( nodeConst10, clamp( dot( normalView, nodeConst3 ), 0.0, 1.0 ), clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst10, clamp( dot( normalView, nodeConst6 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );

	for ( var i : i32 = 0; i < render.nodeUniform15; i ++ ) {

		irradiance = ( irradiance + mix( nodeUniform16.value[ i ].xyz, nodeUniform17.value[ i ].xyz, ( ( dot( normalWorld, nodeUniform18.value[ i ].xyz ) * 0.5 ) + 0.5 ) ) );

	}

	dynSpotDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynSpotSpecular = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < render.nodeUniform19; i ++ ) {

		nodeVar4 = ( nodeUniform20.value[ i ].xyz - nodeVar2 );
		nodeVar5 = normalize( nodeVar4 );
		nodeVar6 = ( ( nodeUniform21.value[ i ].xyz * vec3<f32>( smoothstep( nodeUniform22.value[ i ].x, nodeUniform22.value[ i ].y, dot( nodeVar5, nodeUniform23.value[ i ].xyz ) ) ) ) * vec3<f32>( fn54( length( nodeVar4 ), nodeUniform20.value[ i ].w, nodeUniform23.value[ i ].w ) ) );
		nodeVar7 = ( vec3<f32>( clamp( dot( normalView, nodeVar5 ), 0.0, 1.0 ) ) * nodeVar6 );
		let nodeConst11 = clamp( dot( nodeVar0, normalize( ( nodeVar5 + nodeVar0 ) ) ), 0.0, 1.0 );
		let nodeConst12 = exp2( ( ( ( nodeConst11 * -5.55473 ) - 6.98316 ) * nodeConst11 ) );
		dynSpotDiffuse = ( dynSpotDiffuse + ( ( nodeVar7 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst12 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst12 ) ) ) ) ) );
		let nodeConst13 = normalize( ( nodeVar5 + nodeVar0 ) );
		let nodeConst14 = clamp( dot( nodeVar0, nodeConst13 ), 0.0, 1.0 );
		let nodeConst15 = exp2( ( ( ( nodeConst14 * -5.55473 ) - 6.98316 ) * nodeConst14 ) );
		let nodeConst16 = max( Roughness, 0.045 );
		let nodeConst17 = ( nodeConst16 * nodeConst16 );
		dynSpotSpecular = ( dynSpotSpecular + ( ( nodeVar7 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst15 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst15 ) ) ) * vec3<f32>( fn120( nodeConst17, clamp( dot( normalView, nodeVar5 ), 0.0, 1.0 ), clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst17, clamp( dot( normalView, nodeConst13 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );

	}

	directDiffuse = ( directDiffuse + dynSpotDiffuse );
	directSpecular = ( directSpecular + dynSpotSpecular );
	nodeVar8 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar8 );
	nodeVar9 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar9 );
	let nodeConst18 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst18 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst18 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst18 ) ), vec3<f32>( nodeConst18 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
