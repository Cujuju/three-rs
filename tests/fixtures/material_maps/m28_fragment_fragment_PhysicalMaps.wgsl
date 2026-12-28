// Three.js r187dev - Node System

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
var<private> Output : vec4<f32>;
var<private> sheenSpecularDirect : vec3<f32>;
var<private> sheenSpecularIndirect : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar4 : vec2<f32>;
var<private> singleScatteringDielectric : vec3<f32>;
var<private> multiScatteringDielectric : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> directSpecular : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> iblIrradiance : vec3<f32>;
var<private> singleScatteringMetallic : vec3<f32>;
var<private> multiScatteringMetallic : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn D_Charlie ( roughness : f32, dotNH : f32 ) -> f32 {

	

	let nodeConst0 = ( 1.0 / ( roughness * roughness ) );

	return ( ( ( 2.0 + nodeConst0 ) * pow( max( ( 1.0 - ( dotNH * dotNH ) ), 0.0078125 ), ( nodeConst0 * 0.5 ) ) ) / 6.283185307179586 );

}


fn V_Neubelt ( dotNV : f32, dotNL : f32 ) -> f32 {

	


	return clamp( ( 1.0 / ( 4.0 * ( ( dotNL + dotNV ) - ( dotNL * dotNV ) ) ) ), 0.0, 1.0 );

}


fn V_GGX_SmithCorrelated ( alpha : f32, dotNL : f32, dotNV : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );

	return ( 0.5 / max( ( ( dotNL * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNV * dotNV ) ) ) ) ) + ( dotNV * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNL * dotNL ) ) ) ) ) ), 0.000001 ) );

}


fn D_GGX ( alpha : f32, dotNH : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );
	let nodeConst1 = ( 1.0 - ( ( dotNH * dotNH ) * ( 1.0 - nodeConst0 ) ) );

	return ( ( nodeConst0 / ( nodeConst1 * nodeConst1 ) ) * 0.3183098861837907 );

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) nodeVarying6 : vec2<f32> ) -> OutputStruct {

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
	nodeVar0 = textureSample( nodeUniform9, nodeUniform9_sampler, ( object.nodeUniform10 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	SpecularColor = ( min( ( vec3<f32>( ( nodeConst1 * nodeConst1 ) ) * object.nodeUniform7 ), vec3<f32>( 1.0, 1.0, 1.0 ) ) * vec3<f32>( ( object.nodeUniform8 * nodeVar0.w ) ) );
	SpecularColorBlended = mix( SpecularColor, DiffuseColor.xyz, Metalness );
	SpecularF90 = mix( ( object.nodeUniform8 * nodeVar0.w ), 1.0, Metalness );
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform2 ) ) );
	nodeVar1 = textureSample( nodeUniform12, nodeUniform12_sampler, ( object.nodeUniform13 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	DiffuseRoughness = clamp( ( object.nodeUniform11 * nodeVar1.x ), 0.0, 1.0 );
	nodeVar2 = textureSample( nodeUniform16, nodeUniform16_sampler, ( object.nodeUniform17 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	Sheen = ( ( object.nodeUniform14 * vec3<f32>( object.nodeUniform15 ) ) * nodeVar2.xyz );
	nodeVar3 = textureSample( nodeUniform19, nodeUniform19_sampler, ( object.nodeUniform20 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	SheenRoughness = clamp( ( object.nodeUniform18 * nodeVar3.w ), 0.0001, 1.0 );
	EmissiveColor = ( object.nodeUniform21 * vec3<f32>( object.nodeUniform22 ) );
	sheenSpecularDirect = vec3<f32>( 0.0, 0.0, 0.0 );
	sheenSpecularIndirect = vec3<f32>( 0.0, 0.0, 0.0 );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	nodeVar4 = textureSample( nodeUniform23, nodeUniform23_sampler, vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ).xy;
	let dfg = nodeVar4;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	singleScatteringDielectric = vec3<f32>( 0.0, 0.0, 0.0 );
	multiScatteringDielectric = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst2 = ( ( SpecularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( SpecularF90 * dfg.y ) ) );
	singleScatteringDielectric = ( singleScatteringDielectric + nodeConst2 );
	let nodeConst3 = ( SpecularColor + ( ( vec3<f32>( 1.0 ) - SpecularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst4 = ( 1.0 - ( dfg.x + dfg.y ) );
	multiScatteringDielectric = ( multiScatteringDielectric + ( ( ( nodeConst2 * nodeConst3 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst4 ) * nodeConst3 ) ) ) * vec3<f32>( nodeConst4 ) ) );
	let nodeConst5 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform26 - render.nodeUniform27 ), 0.0 ) ).xyz );
	nodeVar5 = ( vec3<f32>( clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 ) ) * render.nodeUniform28 );
	sheenSpecularDirect = ( sheenSpecularDirect + ( nodeVar5 * ( ( Sheen * vec3<f32>( D_Charlie( SheenRoughness, clamp( dot( normalView, normalize( ( nodeConst5 + positionViewDirection ) ) ), 0.0, 1.0 ) ) ) ) * vec3<f32>( V_Neubelt( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ), clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 ) ) ) ) ) );
	let nodeConst6 = ( SheenRoughness * SheenRoughness );
	let nodeConst7 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	let nodeConst8 = ( SheenRoughness * SheenRoughness );
	let nodeConst9 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	nodeVar5 = ( nodeVar5 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * max( clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst6 * 0.4573 ) ) - ( nodeConst7 * 0.8469 ) ) * clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst6 * 0.467 ) ) - ( nodeConst7 * 0.1255 ) ) ) ), 0.0, 1.0 ), clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst8 * 0.4573 ) ) - ( nodeConst9 * 0.8469 ) ) * clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst8 * 0.467 ) ) - ( nodeConst9 * 0.1255 ) ) ) ), 0.0, 1.0 ) ) ) ) ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( DiffuseRoughness <= 1e-7 ) ) {

		nodeVar6 = ( clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) ) * vec3<f32>( 0.3183098861837907 ) );

	} else {

		let nodeConst10 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		let nodeConst11 = ( 1.0 / ( ( DiffuseRoughness * 0.2877934092108062 ) + 1.0 ) );
		let nodeConst12 = clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 );
		let nodeConst13 = clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 );
		let nodeConst14 = ( dot( nodeConst5, positionViewDirection ) - ( nodeConst12 * nodeConst13 ) );

		if ( ( nodeConst14 > 0.0 ) ) {

			nodeVar7 = ( nodeConst14 / max( max( nodeConst12, nodeConst13 ), 1e-7 ) );

		} else {

			nodeVar7 = nodeConst14;

		}

		let nodeConst15 = ( nodeConst11 * ( ( DiffuseRoughness * 0.07248821245692394 ) + 1.0 ) );
		let nodeConst16 = ( 1.0 - nodeConst13 );
		let nodeConst17 = ( 1.0 - nodeConst12 );
		nodeVar6 = ( ( ( ( nodeConst10 * vec3<f32>( 0.3183098861837907 ) ) * vec3<f32>( nodeConst11 ) ) * vec3<f32>( ( ( DiffuseRoughness * nodeVar7 ) + 1.0 ) ) ) + ( ( ( ( ( ( ( nodeConst10 * nodeConst10 ) * vec3<f32>( nodeConst15 ) ) / max( ( vec3<f32>( 1.0 ) - ( nodeConst10 * vec3<f32>( ( 1.0 - nodeConst15 ) ) ) ), vec3<f32>( 1e-7 ) ) ) * vec3<f32>( 0.3183098861837907 ) ) * vec3<f32>( max( ( 1.0 - ( nodeConst11 * ( ( DiffuseRoughness * ( nodeConst16 * ( ( nodeConst16 * ( ( nodeConst16 * ( ( nodeConst16 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) ) ), 1e-7 ) ) ) * vec3<f32>( max( ( 1.0 - ( nodeConst11 * ( ( DiffuseRoughness * ( nodeConst17 * ( ( nodeConst17 * ( ( nodeConst17 * ( ( nodeConst17 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) ) ), 1e-7 ) ) ) / vec3<f32>( max( ( 1.0 - nodeConst15 ), 1e-7 ) ) ) );

	}

	let nodeConst18 = clamp( dot( positionViewDirection, normalize( ( nodeConst5 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst19 = exp2( ( ( ( nodeConst18 * -5.55473 ) - 6.98316 ) * nodeConst18 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar5 * ( nodeVar6 * vec3<f32>( ( 1.0 - Metalness ) ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst19 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst19 ) ) ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst20 = normalize( ( nodeConst5 + positionViewDirection ) );
	let nodeConst21 = clamp( dot( positionViewDirection, nodeConst20 ), 0.0, 1.0 );
	let nodeConst22 = exp2( ( ( ( nodeConst21 * -5.55473 ) - 6.98316 ) * nodeConst21 ) );
	let nodeConst23 = max( Roughness, 0.045 );
	let nodeConst24 = ( nodeConst23 * nodeConst23 );
	directSpecular = ( directSpecular + ( ( nodeVar5 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst22 ) ) ) + vec3<f32>( ( 1.0 * nodeConst22 ) ) ) * vec3<f32>( V_GGX_SmithCorrelated( nodeConst24, clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( D_GGX( nodeConst24, clamp( dot( normalView, nodeConst20 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( DiffuseRoughness <= 1e-7 ) ) {

		nodeVar8 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );

	} else {

		let nodeConst25 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		let nodeConst26 = ( 1.0 / ( ( DiffuseRoughness * 0.2877934092108062 ) + 1.0 ) );
		let nodeConst27 = ( 1.0 - clamp( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ), 0.0, 1.0 ) );
		let nodeConst28 = ( nodeConst26 * ( ( DiffuseRoughness * ( nodeConst27 * ( ( nodeConst27 * ( ( nodeConst27 * ( ( nodeConst27 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) );
		let nodeConst29 = ( nodeConst26 * ( ( DiffuseRoughness * 0.07248821245692394 ) + 1.0 ) );
		nodeVar8 = ( ( nodeConst25 * vec3<f32>( nodeConst28 ) ) + ( ( ( ( nodeConst25 * nodeConst25 ) * vec3<f32>( nodeConst29 ) ) / max( ( vec3<f32>( 1.0 ) - ( nodeConst25 * vec3<f32>( ( 1.0 - nodeConst29 ) ) ) ), vec3<f32>( 1e-7 ) ) ) * vec3<f32>( ( 1.0 - nodeConst28 ) ) ) );

	}

	nodeVar9 = ( ( irradiance * ( ( nodeVar8 * vec3<f32>( ( 1.0 - Metalness ) ) ) * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( singleScatteringDielectric + multiScatteringDielectric ) ) );
	let nodeConst30 = ( SheenRoughness * SheenRoughness );
	let nodeConst31 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	let nodeConst32 = clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst30 * 0.4573 ) ) - ( nodeConst31 * 0.8469 ) ) * clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst30 * 0.467 ) ) - ( nodeConst31 * 0.1255 ) ) ) ), 0.0, 1.0 );
	sheenSpecularIndirect = ( sheenSpecularIndirect + ( ( ( irradiance * Sheen ) * vec3<f32>( nodeConst32 ) ) * vec3<f32>( 0.3183098861837907 ) ) );
	nodeVar9 = ( nodeVar9 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * nodeConst32 ) ) ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar9 );
	iblIrradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst33 = ( SheenRoughness * SheenRoughness );
	let nodeConst34 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	sheenSpecularIndirect = ( sheenSpecularIndirect + ( ( ( iblIrradiance * Sheen ) * vec3<f32>( clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst33 * 0.4573 ) ) - ( nodeConst34 * 0.8469 ) ) * clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst33 * 0.467 ) ) - ( nodeConst34 * 0.1255 ) ) ) ), 0.0, 1.0 ) ) ) * vec3<f32>( 0.3183098861837907 ) ) );
	singleScatteringMetallic = vec3<f32>( 0.0, 0.0, 0.0 );
	multiScatteringMetallic = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst35 = ( ( DiffuseColor.xyz * vec3<f32>( dfg.x ) ) + vec3<f32>( ( SpecularF90 * dfg.y ) ) );
	singleScatteringMetallic = ( singleScatteringMetallic + nodeConst35 );
	let nodeConst36 = ( DiffuseColor.xyz + ( ( vec3<f32>( 1.0 ) - DiffuseColor.xyz ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst37 = ( 1.0 - ( dfg.x + dfg.y ) );
	multiScatteringMetallic = ( multiScatteringMetallic + ( ( ( nodeConst35 * nodeConst36 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst37 ) * nodeConst36 ) ) ) * vec3<f32>( nodeConst37 ) ) );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst38 = ( iblIrradiance * vec3<f32>( 0.3183098861837907 ) );
	nodeVar10 = ( ( radiance * mix( singleScatteringDielectric, singleScatteringMetallic, Metalness ) ) + ( mix( multiScatteringDielectric, multiScatteringMetallic, Metalness ) * nodeConst38 ) );

	if ( ( DiffuseRoughness <= 1e-7 ) ) {

		nodeVar11 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );

	} else {

		let nodeConst39 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		let nodeConst40 = ( 1.0 / ( ( DiffuseRoughness * 0.2877934092108062 ) + 1.0 ) );
		let nodeConst41 = ( 1.0 - clamp( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ), 0.0, 1.0 ) );
		let nodeConst42 = ( nodeConst40 * ( ( DiffuseRoughness * ( nodeConst41 * ( ( nodeConst41 * ( ( nodeConst41 * ( ( nodeConst41 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) );
		let nodeConst43 = ( nodeConst40 * ( ( DiffuseRoughness * 0.07248821245692394 ) + 1.0 ) );
		nodeVar11 = ( ( nodeConst39 * vec3<f32>( nodeConst42 ) ) + ( ( ( ( nodeConst39 * nodeConst39 ) * vec3<f32>( nodeConst43 ) ) / max( ( vec3<f32>( 1.0 ) - ( nodeConst39 * vec3<f32>( ( 1.0 - nodeConst43 ) ) ) ), vec3<f32>( 1e-7 ) ) ) * vec3<f32>( ( 1.0 - nodeConst42 ) ) ) );

	}

	nodeVar12 = ( ( ( nodeVar11 * vec3<f32>( ( 1.0 - Metalness ) ) ) * ( vec3<f32>( 1.0 ) - ( singleScatteringDielectric + multiScatteringDielectric ) ) ) * nodeConst38 );
	let nodeConst44 = ( SheenRoughness * SheenRoughness );
	let nodeConst45 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	let nodeConst46 = ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst44 * 0.4573 ) ) - ( nodeConst45 * 0.8469 ) ) * clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst44 * 0.467 ) ) - ( nodeConst45 * 0.1255 ) ) ) ), 0.0, 1.0 ) ) );
	nodeVar10 = ( nodeVar10 * vec3<f32>( nodeConst46 ) );
	nodeVar12 = ( nodeVar12 * vec3<f32>( nodeConst46 ) );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar10 );
	indirectDiffuse = ( indirectDiffuse + nodeVar12 );
	ambientOcclusion = 1.0;
	sheenSpecularIndirect = ( sheenSpecularIndirect * vec3<f32>( ambientOcclusion ) );
	indirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );
	indirectSpecular = ( indirectSpecular * vec3<f32>( clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	outgoingLight = ( ( outgoingLight + sheenSpecularDirect ) + sheenSpecularIndirect );
	let nodeConst47 = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst47;

	// result

	output.color = nodeConst47;

	return output;

}
