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
@binding( 1 ) @group( 1 ) var nodeUniform13_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform13 : texture_2d<f32>;

struct nodeUniform16Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 1 ) @group( 0 )
var<uniform> nodeUniform16 : nodeUniform16Struct;

struct nodeUniform17Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 2 ) @group( 0 )
var<uniform> nodeUniform17 : nodeUniform17Struct;

struct nodeUniform20Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 3 ) @group( 0 )
var<uniform> nodeUniform20 : nodeUniform20Struct;

struct nodeUniform21Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 4 ) @group( 0 )
var<uniform> nodeUniform21 : nodeUniform21Struct;

struct nodeUniform22Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 5 ) @group( 0 )
var<uniform> nodeUniform22 : nodeUniform22Struct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : f32,
	nodeUniform14 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform15 : i32,
	nodeUniform18 : vec3<f32>,
	nodeUniform19 : i32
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
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> Clearcoat : f32;
var<private> ClearcoatRoughness : f32;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> clearcoatRadiance : vec3<f32>;
var<private> clearcoatSpecularDirect : vec3<f32>;
var<private> clearcoatSpecularIndirect : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> dynDirectionalDiffuse : vec3<f32>;
var<private> dynDirectionalSpecular : vec3<f32>;
var<private> clearcoatNormalView : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> dynPointDiffuse : vec3<f32>;
var<private> dynPointSpecular : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec3<f32>;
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


fn fn120 ( alpha : f32, dotNL : f32, dotNV : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );

	return ( 0.5 / max( ( ( dotNL * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNV * dotNV ) ) ) ) ) + ( dotNV * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNL * dotNL ) ) ) ) ) ), 0.000001 ) );

}


fn fn122 ( alpha : f32, dotNH : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );
	let nodeConst1 = ( 1.0 - ( ( dotNH * dotNH ) * ( 1.0 - nodeConst0 ) ) );

	return ( ( nodeConst0 / ( nodeConst1 * nodeConst1 ) ) * 0.3183098861837907 );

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
	IOR = object.nodeUniform6;
	let nodeConst1 = ( ( IOR - 1.0 ) / ( IOR + 1.0 ) );
	SpecularColor = ( min( ( vec3<f32>( ( nodeConst1 * nodeConst1 ) ) * object.nodeUniform7 ), vec3<f32>( 1.0, 1.0, 1.0 ) ) * vec3<f32>( object.nodeUniform8 ) );
	SpecularColorBlended = mix( SpecularColor, DiffuseColor.xyz, Metalness );
	SpecularF90 = mix( object.nodeUniform8, 1.0, Metalness );
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform2 ) ) );
	Clearcoat = object.nodeUniform9;
	let nodeConst2 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	ClearcoatRoughness = min( ( max( object.nodeUniform10, 0.045 ) + max( max( nodeConst2.x, nodeConst2.y ), nodeConst2.z ) ), 1.0 );
	EmissiveColor = ( object.nodeUniform11 * vec3<f32>( object.nodeUniform12 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	clearcoatRadiance = vec3<f32>( 0.0, 0.0, 0.0 );
	clearcoatSpecularDirect = vec3<f32>( 0.0, 0.0, 0.0 );
	clearcoatSpecularIndirect = vec3<f32>( 0.0, 0.0, 0.0 );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	var nodeVar0 : vec3<f32> = positionViewDirection;
	let nodeConst3 = vec2<f32>( Roughness, clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) );
	nodeVar1 = textureSampleLevel( nodeUniform13, nodeUniform13_sampler, nodeConst3, 0.0 ).xy;
	let dfg = nodeVar1;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	dynDirectionalDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynDirectionalSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	clearcoatNormalView = NORMAL_normalView;

	for ( var i : i32 = 0; i < render.nodeUniform15; i ++ ) {

		nodeVar2 = nodeUniform16.value[ i ].xyz;
		nodeVar3 = normalize( nodeUniform17.value[ i ].xyz );
		nodeVar4 = ( vec3<f32>( clamp( dot( normalView, nodeVar3 ), 0.0, 1.0 ) ) * nodeVar2 );
		let nodeConst4 = normalize( ( nodeVar3 + nodeVar0 ) );
		let nodeConst5 = clamp( dot( nodeVar0, nodeConst4 ), 0.0, 1.0 );
		let nodeConst6 = exp2( ( ( ( nodeConst5 * -5.55473 ) - 6.98316 ) * nodeConst5 ) );
		let nodeConst7 = max( ClearcoatRoughness, 0.045 );
		let nodeConst8 = ( nodeConst7 * nodeConst7 );
		clearcoatSpecularDirect = ( clearcoatSpecularDirect + ( ( vec3<f32>( clamp( dot( clearcoatNormalView, nodeVar3 ), 0.0, 1.0 ) ) * nodeVar2 ) * ( ( ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst6 ) ) ) + vec3<f32>( ( 1.0 * nodeConst6 ) ) ) * vec3<f32>( fn120( nodeConst8, clamp( dot( clearcoatNormalView, nodeVar3 ), 0.0, 1.0 ), clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst8, clamp( dot( clearcoatNormalView, nodeConst4 ), 0.0, 1.0 ) ) ) ) ) );
		let nodeConst9 = clamp( dot( nodeVar0, normalize( ( nodeVar3 + nodeVar0 ) ) ), 0.0, 1.0 );
		let nodeConst10 = exp2( ( ( ( nodeConst9 * -5.55473 ) - 6.98316 ) * nodeConst9 ) );
		dynDirectionalDiffuse = ( dynDirectionalDiffuse + ( ( nodeVar4 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst10 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst10 ) ) ) ) ) );
		let nodeConst11 = normalize( ( nodeVar3 + nodeVar0 ) );
		let nodeConst12 = clamp( dot( nodeVar0, nodeConst11 ), 0.0, 1.0 );
		let nodeConst13 = exp2( ( ( ( nodeConst12 * -5.55473 ) - 6.98316 ) * nodeConst12 ) );
		let nodeConst14 = max( Roughness, 0.045 );
		let nodeConst15 = ( nodeConst14 * nodeConst14 );
		dynDirectionalSpecular = ( dynDirectionalSpecular + ( ( nodeVar4 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst13 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst13 ) ) ) * vec3<f32>( fn120( nodeConst15, clamp( dot( normalView, nodeVar3 ), 0.0, 1.0 ), clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst15, clamp( dot( normalView, nodeConst11 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );

	}

	directDiffuse = ( directDiffuse + dynDirectionalDiffuse );
	directSpecular = ( directSpecular + dynDirectionalSpecular );
	irradiance = ( irradiance + render.nodeUniform18 );
	dynPointDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynPointSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	var nodeVar5 : vec3<f32> = v_positionView;

	for ( var i : i32 = 0; i < render.nodeUniform19; i ++ ) {

		nodeVar6 = ( nodeUniform20.value[ i ].xyz - nodeVar5 );
		nodeVar7 = normalize( nodeVar6 );
		nodeVar8 = ( nodeUniform21.value[ i ].xyz * vec3<f32>( fn54( length( nodeVar6 ), nodeUniform20.value[ i ].w, nodeUniform22.value[ i ].x ) ) );
		nodeVar9 = ( vec3<f32>( clamp( dot( normalView, nodeVar7 ), 0.0, 1.0 ) ) * nodeVar8 );
		let nodeConst16 = normalize( ( nodeVar7 + nodeVar0 ) );
		let nodeConst17 = clamp( dot( nodeVar0, nodeConst16 ), 0.0, 1.0 );
		let nodeConst18 = exp2( ( ( ( nodeConst17 * -5.55473 ) - 6.98316 ) * nodeConst17 ) );
		let nodeConst19 = max( ClearcoatRoughness, 0.045 );
		let nodeConst20 = ( nodeConst19 * nodeConst19 );
		clearcoatSpecularDirect = ( clearcoatSpecularDirect + ( ( vec3<f32>( clamp( dot( clearcoatNormalView, nodeVar7 ), 0.0, 1.0 ) ) * nodeVar8 ) * ( ( ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst18 ) ) ) + vec3<f32>( ( 1.0 * nodeConst18 ) ) ) * vec3<f32>( fn120( nodeConst20, clamp( dot( clearcoatNormalView, nodeVar7 ), 0.0, 1.0 ), clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst20, clamp( dot( clearcoatNormalView, nodeConst16 ), 0.0, 1.0 ) ) ) ) ) );
		let nodeConst21 = clamp( dot( nodeVar0, normalize( ( nodeVar7 + nodeVar0 ) ) ), 0.0, 1.0 );
		let nodeConst22 = exp2( ( ( ( nodeConst21 * -5.55473 ) - 6.98316 ) * nodeConst21 ) );
		dynPointDiffuse = ( dynPointDiffuse + ( ( nodeVar9 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst22 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst22 ) ) ) ) ) );
		let nodeConst23 = normalize( ( nodeVar7 + nodeVar0 ) );
		let nodeConst24 = clamp( dot( nodeVar0, nodeConst23 ), 0.0, 1.0 );
		let nodeConst25 = exp2( ( ( ( nodeConst24 * -5.55473 ) - 6.98316 ) * nodeConst24 ) );
		let nodeConst26 = max( Roughness, 0.045 );
		let nodeConst27 = ( nodeConst26 * nodeConst26 );
		dynPointSpecular = ( dynPointSpecular + ( ( nodeVar9 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst25 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst25 ) ) ) * vec3<f32>( fn120( nodeConst27, clamp( dot( normalView, nodeVar7 ), 0.0, 1.0 ), clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst27, clamp( dot( normalView, nodeConst23 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );

	}

	directDiffuse = ( directDiffuse + dynPointDiffuse );
	directSpecular = ( directSpecular + dynPointSpecular );
	nodeVar10 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar10 );
	let nodeConst28 = vec2<f32>( ClearcoatRoughness, clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 ) );
	nodeVar11 = textureSampleLevel( nodeUniform13, nodeUniform13_sampler, nodeConst28, 0.0 ).xy;
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect + ( clearcoatRadiance * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( nodeVar11.x ) ) + vec3<f32>( ( 1.0 * nodeVar11.y ) ) ) ) );
	nodeVar12 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar12 );
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect * vec3<f32>( clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( ClearcoatRoughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 ) ) );
	let nodeConst29 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst29 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst29 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst29 ) ), vec3<f32>( nodeConst29 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst30 = clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 );
	let nodeConst31 = exp2( ( ( ( nodeConst30 * -5.55473 ) - 6.98316 ) * nodeConst30 ) );
	outgoingLight = ( ( outgoingLight * ( vec3<f32>( 1.0 ) - ( vec3<f32>( Clearcoat ) * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst31 ) ) ) + vec3<f32>( ( 1.0 * nodeConst31 ) ) ) ) ) ) + ( ( clearcoatSpecularDirect + clearcoatSpecularIndirect ) * vec3<f32>( Clearcoat ) ) );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
