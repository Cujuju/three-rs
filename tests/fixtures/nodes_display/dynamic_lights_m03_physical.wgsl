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

struct nodeUniform21Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 1 ) @group( 0 )
var<uniform> nodeUniform21 : nodeUniform21Struct;

struct nodeUniform22Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 2 ) @group( 0 )
var<uniform> nodeUniform22 : nodeUniform22Struct;

struct nodeUniform23Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 3 ) @group( 0 )
var<uniform> nodeUniform23 : nodeUniform23Struct;

struct nodeUniform25Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 4 ) @group( 0 )
var<uniform> nodeUniform25 : nodeUniform25Struct;

struct nodeUniform26Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 5 ) @group( 0 )
var<uniform> nodeUniform26 : nodeUniform26Struct;

struct nodeUniform27Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 6 ) @group( 0 )
var<uniform> nodeUniform27 : nodeUniform27Struct;

struct nodeUniform28Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 7 ) @group( 0 )
var<uniform> nodeUniform28 : nodeUniform28Struct;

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
	nodeUniform20 : i32,
	nodeUniform24 : i32,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform15 : vec3<f32>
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
var<private> nodeVar3 : vec3<f32>;
var<private> clearcoatNormalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> dynSpotDiffuse : vec3<f32>;
var<private> dynSpotSpecular : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec3<f32>;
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
	var nodeVar2 : vec3<f32> = v_positionView;
	let nodeConst4 = ( render.nodeUniform15 - nodeVar2 );
	let nodeConst5 = normalize( nodeConst4 );
	let nodeConst6 = ( render.nodeUniform16 * vec3<f32>( fn54( length( nodeConst4 ), render.nodeUniform17, render.nodeUniform18 ) ) );
	nodeVar3 = ( vec3<f32>( clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 ) ) * nodeConst6 );
	clearcoatNormalView = NORMAL_normalView;
	let nodeConst7 = normalize( ( nodeConst5 + nodeVar0 ) );
	let nodeConst8 = clamp( dot( nodeVar0, nodeConst7 ), 0.0, 1.0 );
	let nodeConst9 = exp2( ( ( ( nodeConst8 * -5.55473 ) - 6.98316 ) * nodeConst8 ) );
	let nodeConst10 = max( ClearcoatRoughness, 0.045 );
	let nodeConst11 = ( nodeConst10 * nodeConst10 );
	clearcoatSpecularDirect = ( clearcoatSpecularDirect + ( ( vec3<f32>( clamp( dot( clearcoatNormalView, nodeConst5 ), 0.0, 1.0 ) ) * nodeConst6 ) * ( ( ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst9 ) ) ) + vec3<f32>( ( 1.0 * nodeConst9 ) ) ) * vec3<f32>( fn120( nodeConst11, clamp( dot( clearcoatNormalView, nodeConst5 ), 0.0, 1.0 ), clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst11, clamp( dot( clearcoatNormalView, nodeConst7 ), 0.0, 1.0 ) ) ) ) ) );
	let nodeConst12 = clamp( dot( nodeVar0, normalize( ( nodeConst5 + nodeVar0 ) ) ), 0.0, 1.0 );
	let nodeConst13 = exp2( ( ( ( nodeConst12 * -5.55473 ) - 6.98316 ) * nodeConst12 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar3 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst13 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst13 ) ) ) ) ) );
	let nodeConst14 = normalize( ( nodeConst5 + nodeVar0 ) );
	let nodeConst15 = clamp( dot( nodeVar0, nodeConst14 ), 0.0, 1.0 );
	let nodeConst16 = exp2( ( ( ( nodeConst15 * -5.55473 ) - 6.98316 ) * nodeConst15 ) );
	let nodeConst17 = max( Roughness, 0.045 );
	let nodeConst18 = ( nodeConst17 * nodeConst17 );
	directSpecular = ( directSpecular + ( ( nodeVar3 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst16 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst16 ) ) ) * vec3<f32>( fn120( nodeConst18, clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 ), clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst18, clamp( dot( normalView, nodeConst14 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );

	for ( var i : i32 = 0; i < render.nodeUniform20; i ++ ) {

		irradiance = ( irradiance + mix( nodeUniform21.value[ i ].xyz, nodeUniform22.value[ i ].xyz, ( ( dot( normalWorld, nodeUniform23.value[ i ].xyz ) * 0.5 ) + 0.5 ) ) );

	}

	dynSpotDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynSpotSpecular = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < render.nodeUniform24; i ++ ) {

		nodeVar4 = ( nodeUniform25.value[ i ].xyz - nodeVar2 );
		nodeVar5 = normalize( nodeVar4 );
		nodeVar6 = ( ( nodeUniform26.value[ i ].xyz * vec3<f32>( smoothstep( nodeUniform27.value[ i ].x, nodeUniform27.value[ i ].y, dot( nodeVar5, nodeUniform28.value[ i ].xyz ) ) ) ) * vec3<f32>( fn54( length( nodeVar4 ), nodeUniform25.value[ i ].w, nodeUniform28.value[ i ].w ) ) );
		nodeVar7 = ( vec3<f32>( clamp( dot( normalView, nodeVar5 ), 0.0, 1.0 ) ) * nodeVar6 );
		let nodeConst19 = normalize( ( nodeVar5 + nodeVar0 ) );
		let nodeConst20 = clamp( dot( nodeVar0, nodeConst19 ), 0.0, 1.0 );
		let nodeConst21 = exp2( ( ( ( nodeConst20 * -5.55473 ) - 6.98316 ) * nodeConst20 ) );
		let nodeConst22 = max( ClearcoatRoughness, 0.045 );
		let nodeConst23 = ( nodeConst22 * nodeConst22 );
		clearcoatSpecularDirect = ( clearcoatSpecularDirect + ( ( vec3<f32>( clamp( dot( clearcoatNormalView, nodeVar5 ), 0.0, 1.0 ) ) * nodeVar6 ) * ( ( ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst21 ) ) ) + vec3<f32>( ( 1.0 * nodeConst21 ) ) ) * vec3<f32>( fn120( nodeConst23, clamp( dot( clearcoatNormalView, nodeVar5 ), 0.0, 1.0 ), clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst23, clamp( dot( clearcoatNormalView, nodeConst19 ), 0.0, 1.0 ) ) ) ) ) );
		let nodeConst24 = clamp( dot( nodeVar0, normalize( ( nodeVar5 + nodeVar0 ) ) ), 0.0, 1.0 );
		let nodeConst25 = exp2( ( ( ( nodeConst24 * -5.55473 ) - 6.98316 ) * nodeConst24 ) );
		dynSpotDiffuse = ( dynSpotDiffuse + ( ( nodeVar7 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst25 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst25 ) ) ) ) ) );
		let nodeConst26 = normalize( ( nodeVar5 + nodeVar0 ) );
		let nodeConst27 = clamp( dot( nodeVar0, nodeConst26 ), 0.0, 1.0 );
		let nodeConst28 = exp2( ( ( ( nodeConst27 * -5.55473 ) - 6.98316 ) * nodeConst27 ) );
		let nodeConst29 = max( Roughness, 0.045 );
		let nodeConst30 = ( nodeConst29 * nodeConst29 );
		dynSpotSpecular = ( dynSpotSpecular + ( ( nodeVar7 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst28 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst28 ) ) ) * vec3<f32>( fn120( nodeConst30, clamp( dot( normalView, nodeVar5 ), 0.0, 1.0 ), clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst30, clamp( dot( normalView, nodeConst26 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );

	}

	directDiffuse = ( directDiffuse + dynSpotDiffuse );
	directSpecular = ( directSpecular + dynSpotSpecular );
	nodeVar8 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar8 );
	let nodeConst31 = vec2<f32>( ClearcoatRoughness, clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 ) );
	nodeVar9 = textureSampleLevel( nodeUniform13, nodeUniform13_sampler, nodeConst31, 0.0 ).xy;
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect + ( clearcoatRadiance * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( nodeVar9.x ) ) + vec3<f32>( ( 1.0 * nodeVar9.y ) ) ) ) );
	nodeVar10 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar10 );
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect * vec3<f32>( clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( ClearcoatRoughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 ) ) );
	let nodeConst32 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, nodeVar0 ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst32 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst32 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst32 ) ), vec3<f32>( nodeConst32 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst33 = clamp( dot( clearcoatNormalView, nodeVar0 ), 0.0, 1.0 );
	let nodeConst34 = exp2( ( ( ( nodeConst33 * -5.55473 ) - 6.98316 ) * nodeConst33 ) );
	outgoingLight = ( ( outgoingLight * ( vec3<f32>( 1.0 ) - ( vec3<f32>( Clearcoat ) * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst34 ) ) ) + vec3<f32>( ( 1.0 * nodeConst34 ) ) ) ) ) ) + ( ( clearcoatSpecularDirect + clearcoatSpecularIndirect ) * vec3<f32>( Clearcoat ) ) );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
