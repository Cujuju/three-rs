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
@binding( 1 ) @group( 1 ) var nodeUniform9_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform9 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform12_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform12 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform16_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform16 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform19_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform19 : texture_2d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform23_sampler : sampler;
@binding( 10 ) @group( 1 ) var nodeUniform23 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform10 : mat3x3<f32>,
	nodeUniform11 : f32,
	nodeUniform13 : mat3x3<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform15 : f32,
	nodeUniform17 : mat3x3<f32>,
	nodeUniform18 : f32,
	nodeUniform20 : mat3x3<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform22 : f32,
	nodeUniform24 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform27 : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Metalness : f32;
var<private> Roughness : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> IOR : f32;
var<private> SpecularColor : vec3<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> DiffuseRoughness : f32;
var<private> nodeVar1 : vec4<f32>;
var<private> Sheen : vec3<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> SheenRoughness : f32;
var<private> nodeVar3 : vec4<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> sheenSpecularDirect : vec3<f32>;
var<private> sheenSpecularIndirect : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar4 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : f32;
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


fn fn124 ( roughness : f32, dotNH : f32 ) -> f32 {

	

	let nodeConst0 = ( 1.0 / ( roughness * roughness ) );

	return ( ( ( 2.0 + nodeConst0 ) * pow( max( ( 1.0 - ( dotNH * dotNH ) ), 0.0078125 ), ( nodeConst0 * 0.5 ) ) ) / 6.283185307179586 );

}


fn fn125 ( dotNV : f32, dotNL : f32 ) -> f32 {

	


	return clamp( ( 1.0 / ( 4.0 * ( ( dotNL + dotNV ) - ( dotNL * dotNV ) ) ) ), 0.0, 1.0 );

}


fn fn139 ( normal : vec3<f32>, viewDir : vec3<f32>, roughness : f32 ) -> f32 {

	

	let nodeConst0 = ( roughness * roughness );
	let nodeConst1 = ( 1.0 / ( roughness + 0.1 ) );

	return clamp( exp( ( ( ( ( ( -1.9362 + ( roughness * 1.0678 ) ) + ( nodeConst0 * 0.4573 ) ) - ( nodeConst1 * 0.8469 ) ) * clamp( dot( normal, viewDir ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( roughness * 0.5538 ) ) - ( nodeConst0 * 0.467 ) ) - ( nodeConst1 * 0.1255 ) ) ) ), 0.0, 1.0 );

}


fn fn118 ( mu : f32, roughness : f32, A : f32 ) -> f32 {

	

	let nodeConst0 = ( 1.0 - mu );

	return ( A * ( ( roughness * ( nodeConst0 * ( ( nodeConst0 * ( ( nodeConst0 * ( ( nodeConst0 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) );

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


fn fn119 ( diffuseColor : vec3<f32>, roughness : f32, dotNV : f32 ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;


	if ( ( roughness <= 1e-7 ) ) {

		let nodeConst0 = clamp( diffuseColor, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		nodeVar0 = nodeConst0;

	} else {

		let nodeConst0 = clamp( diffuseColor, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		let nodeConst1 = ( 1.0 / ( ( roughness * 0.2877934092108062 ) + 1.0 ) );
		let nodeConst2 = fn118( clamp( dotNV, 0.0, 1.0 ), roughness, nodeConst1 );
		let nodeConst3 = ( nodeConst1 * ( ( roughness * 0.07248821245692394 ) + 1.0 ) );
		nodeVar0 = ( ( nodeConst0 * vec3<f32>( nodeConst2 ) ) + ( ( ( ( nodeConst0 * nodeConst0 ) * vec3<f32>( nodeConst3 ) ) / max( ( vec3<f32>( 1.0 ) - ( nodeConst0 * vec3<f32>( ( 1.0 - nodeConst3 ) ) ) ), vec3<f32>( 1e-7 ) ) ) * vec3<f32>( ( 1.0 - nodeConst2 ) ) ) );

	}


	return nodeVar0;

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) nodeVarying5 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	Metalness = object.nodeUniform2;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst0 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( object.nodeUniform3, 0.045 ) + max( max( nodeConst0.x, nodeConst0.y ), nodeConst0.z ) ), 1.0 );
	IOR = object.nodeUniform6;
	let nodeConst1 = ( ( IOR - 1.0 ) / ( IOR + 1.0 ) );
	nodeVar0 = textureSample( nodeUniform9, nodeUniform9_sampler, ( object.nodeUniform10 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	SpecularColor = ( min( ( vec3<f32>( ( nodeConst1 * nodeConst1 ) ) * object.nodeUniform7 ), vec3<f32>( 1.0, 1.0, 1.0 ) ) * vec3<f32>( ( object.nodeUniform8 * nodeVar0.w ) ) );
	SpecularColorBlended = mix( SpecularColor, DiffuseColor.xyz, Metalness );
	SpecularF90 = mix( ( object.nodeUniform8 * nodeVar0.w ), 1.0, Metalness );
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform2 ) ) );
	nodeVar1 = textureSample( nodeUniform12, nodeUniform12_sampler, ( object.nodeUniform13 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	DiffuseRoughness = clamp( ( object.nodeUniform11 * nodeVar1.x ), 0.0, 1.0 );
	nodeVar2 = textureSample( nodeUniform16, nodeUniform16_sampler, ( object.nodeUniform17 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	Sheen = ( ( object.nodeUniform14 * vec3<f32>( object.nodeUniform15 ) ) * nodeVar2.xyz );
	nodeVar3 = textureSample( nodeUniform19, nodeUniform19_sampler, ( object.nodeUniform20 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	SheenRoughness = clamp( ( object.nodeUniform18 * nodeVar3.w ), 0.0001, 1.0 );
	EmissiveColor = ( object.nodeUniform21 * vec3<f32>( object.nodeUniform22 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	sheenSpecularDirect = vec3<f32>( 0.0, 0.0, 0.0 );
	sheenSpecularIndirect = vec3<f32>( 0.0, 0.0, 0.0 );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst2 = clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 );
	let nodeConst3 = vec2<f32>( Roughness, nodeConst2 );
	nodeVar4 = textureSampleLevel( nodeUniform23, nodeUniform23_sampler, nodeConst3, 0.0 ).xy;
	let dfg = nodeVar4;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst4 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform26 - render.nodeUniform27 ), 0.0 ) ).xyz );
	nodeVar5 = ( vec3<f32>( clamp( dot( normalView, nodeConst4 ), 0.0, 1.0 ) ) * render.nodeUniform28 );
	sheenSpecularDirect = ( sheenSpecularDirect + ( nodeVar5 * ( ( Sheen * vec3<f32>( fn124( SheenRoughness, clamp( dot( normalView, normalize( ( nodeConst4 + positionViewDirection ) ) ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn125( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ), clamp( dot( normalView, nodeConst4 ), 0.0, 1.0 ) ) ) ) ) );
	nodeVar5 = ( nodeVar5 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * max( fn139( normalView, positionViewDirection, SheenRoughness ), fn139( normalView, nodeConst4, SheenRoughness ) ) ) ) ) );

	if ( ( DiffuseRoughness <= 1e-7 ) ) {

		let nodeConst5 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		nodeVar6 = ( nodeConst5 * vec3<f32>( 0.3183098861837907 ) );

	} else {

		let nodeConst5 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		let nodeConst6 = ( 1.0 / ( ( DiffuseRoughness * 0.2877934092108062 ) + 1.0 ) );
		let nodeConst7 = clamp( dot( normalView, nodeConst4 ), 0.0, 1.0 );
		let nodeConst8 = clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 );
		let nodeConst9 = ( dot( nodeConst4, positionViewDirection ) - ( nodeConst7 * nodeConst8 ) );

		if ( ( nodeConst9 > 0.0 ) ) {

			nodeVar7 = ( nodeConst9 / max( max( nodeConst7, nodeConst8 ), 1e-7 ) );

		} else {

			nodeVar7 = nodeConst9;

		}

		let nodeConst10 = ( nodeConst6 * ( ( DiffuseRoughness * 0.07248821245692394 ) + 1.0 ) );
		nodeVar6 = ( ( ( ( nodeConst5 * vec3<f32>( 0.3183098861837907 ) ) * vec3<f32>( nodeConst6 ) ) * vec3<f32>( ( ( DiffuseRoughness * nodeVar7 ) + 1.0 ) ) ) + ( ( ( ( ( ( ( nodeConst5 * nodeConst5 ) * vec3<f32>( nodeConst10 ) ) / max( ( vec3<f32>( 1.0 ) - ( nodeConst5 * vec3<f32>( ( 1.0 - nodeConst10 ) ) ) ), vec3<f32>( 1e-7 ) ) ) * vec3<f32>( 0.3183098861837907 ) ) * vec3<f32>( max( ( 1.0 - fn118( nodeConst8, DiffuseRoughness, nodeConst6 ) ), 1e-7 ) ) ) * vec3<f32>( max( ( 1.0 - fn118( nodeConst7, DiffuseRoughness, nodeConst6 ) ), 1e-7 ) ) ) / vec3<f32>( max( ( 1.0 - nodeConst10 ), 1e-7 ) ) ) );

	}

	let nodeConst11 = clamp( dot( positionViewDirection, normalize( ( nodeConst4 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst12 = exp2( ( ( ( nodeConst11 * -5.55473 ) - 6.98316 ) * nodeConst11 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar5 * ( nodeVar6 * vec3<f32>( ( 1.0 - Metalness ) ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst12 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst12 ) ) ) ) ) );
	let nodeConst13 = normalize( ( nodeConst4 + positionViewDirection ) );
	let nodeConst14 = clamp( dot( positionViewDirection, nodeConst13 ), 0.0, 1.0 );
	let nodeConst15 = exp2( ( ( ( nodeConst14 * -5.55473 ) - 6.98316 ) * nodeConst14 ) );
	let nodeConst16 = max( Roughness, 0.045 );
	let nodeConst17 = ( nodeConst16 * nodeConst16 );
	directSpecular = ( directSpecular + ( ( nodeVar5 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst15 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst15 ) ) ) * vec3<f32>( fn120( nodeConst17, clamp( dot( normalView, nodeConst4 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst17, clamp( dot( normalView, nodeConst13 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	nodeVar8 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( ( fn119( DiffuseColor.xyz, DiffuseRoughness, nodeConst2 ) * vec3<f32>( ( 1.0 - Metalness ) ) ) * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	let nodeConst18 = fn139( normalView, positionViewDirection, SheenRoughness );
	sheenSpecularIndirect = ( sheenSpecularIndirect + ( ( ( ( irradiance * vec3<f32>( ambientOcclusion ) ) * Sheen ) * vec3<f32>( nodeConst18 ) ) * vec3<f32>( 0.3183098861837907 ) ) );
	nodeVar8 = ( nodeVar8 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * nodeConst18 ) ) ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar8 );
	nodeVar9 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	nodeVar9 = ( nodeVar9 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * fn139( normalView, positionViewDirection, SheenRoughness ) ) ) ) );
	indirectSpecular = ( indirectSpecular + nodeVar9 );
	let nodeConst19 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst19 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst19 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst19 ) ), vec3<f32>( nodeConst19 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	outgoingLight = ( ( outgoingLight + sheenSpecularDirect ) + sheenSpecularIndirect );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
