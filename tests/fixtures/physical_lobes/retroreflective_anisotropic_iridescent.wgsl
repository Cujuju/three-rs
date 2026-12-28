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
@binding( 1 ) @group( 1 ) var nodeUniform17_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform17 : texture_2d<f32>;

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
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : vec2<f32>,
	nodeUniform14 : mat4x4<f32>,
	nodeUniform15 : vec3<f32>,
	nodeUniform16 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform20 : vec3<f32>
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
var<private> Retroreflectivity : f32;
var<private> Iridescence : f32;
var<private> IridescenceIOR : f32;
var<private> IridescenceThickness : f32;
var<private> nodeVar0 : vec2<f32>;
var<private> Anisotropy : f32;
var<private> AlphaT : f32;
var<private> AnisotropyT : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> tangentViewFrame : vec3<f32>;
var<private> tangentView : vec3<f32>;
var<private> bitangentViewFrame : vec3<f32>;
var<private> bitangentView : vec3<f32>;
var<private> TBNViewMatrix : mat3x3<f32>;
var<private> AnisotropyB : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar2 : vec2<f32>;
var<private> singleScatteringDielectric : vec3<f32>;
var<private> multiScatteringDielectric : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> singleScatteringMetallic : vec3<f32>;
var<private> multiScatteringMetallic : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> iblIrradiance : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn evalIridescence ( outsideIOR : f32, eta2 : f32, cosTheta1 : f32, thinFilmThickness : f32, baseF0 : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : vec3<f32>;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;

	let nodeConst0 = mix( outsideIOR, eta2, smoothstep( 0.0, 0.03, thinFilmThickness ) );
	let nodeConst1 = ( outsideIOR / nodeConst0 );
	let nodeConst2 = ( 1.0 - ( ( nodeConst1 * nodeConst1 ) * ( 1.0 - ( cosTheta1 * cosTheta1 ) ) ) );

	if ( ( nodeConst2 < 0.0 ) ) {

		return vec3<f32>( 1.0, 1.0, 1.0 );

	}

	let nodeConst3 = ( ( nodeConst0 - outsideIOR ) / ( nodeConst0 + outsideIOR ) );
	let nodeConst4 = exp2( ( ( ( cosTheta1 * -5.55473 ) - 6.98316 ) * cosTheta1 ) );
	let nodeConst5 = ( ( ( nodeConst3 * nodeConst3 ) * ( 1.0 - nodeConst4 ) ) + ( 1.0 * nodeConst4 ) );
	let nodeConst6 = ( 1.0 - nodeConst5 );
	let nodeConst7 = sqrt( clamp( baseF0, vec3<f32>( 0.0 ), vec3<f32>( 0.9999 ) ) );
	let nodeConst8 = ( ( vec3<f32>( 1.0, 1.0, 1.0 ) + nodeConst7 ) / ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeConst7 ) );
	let nodeConst9 = vec3<f32>( nodeConst0 );
	let nodeConst10 = ( ( nodeConst8 - nodeConst9 ) / ( nodeConst8 + nodeConst9 ) );
	let nodeConst11 = sqrt( nodeConst2 );
	let nodeConst12 = exp2( ( ( ( nodeConst11 * -5.55473 ) - 6.98316 ) * nodeConst11 ) );
	let nodeConst13 = ( ( ( nodeConst10 * nodeConst10 ) * vec3<f32>( ( 1.0 - nodeConst12 ) ) ) + vec3<f32>( ( 1.0 * nodeConst12 ) ) );
	let nodeConst14 = clamp( ( vec3<f32>( nodeConst5 ) * nodeConst13 ), vec3<f32>( 0.00001 ), vec3<f32>( 0.9999 ) );
	let nodeConst15 = ( ( vec3<f32>( ( nodeConst6 * nodeConst6 ) ) * nodeConst13 ) / ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeConst14 ) );
	nodeVar0 = ( vec3<f32>( nodeConst5 ) + nodeConst15 );
	nodeVar1 = ( nodeConst15 - vec3<f32>( nodeConst6 ) );

	for ( var m : i32 = 1; m <= 2; m ++ ) {

		nodeVar1 = ( nodeVar1 * sqrt( nodeConst14 ) );
		let nodeConst16 = ( ( f32( m ) * ( ( ( nodeConst0 * thinFilmThickness ) * nodeConst11 ) * 2.0 ) ) * 6.283185307179586e-9 );

		if ( ( nodeConst0 < outsideIOR ) ) {

			nodeVar2 = 3.141592653589793;

		} else {

			nodeVar2 = 0.0;

		}


		if ( ( nodeConst8.x < nodeConst0 ) ) {

			nodeVar3 = 3.141592653589793;

		} else {

			nodeVar3 = 0.0;

		}


		if ( ( nodeConst8.y < nodeConst0 ) ) {

			nodeVar4 = 3.141592653589793;

		} else {

			nodeVar4 = 0.0;

		}


		if ( ( nodeConst8.z < nodeConst0 ) ) {

			nodeVar5 = 3.141592653589793;

		} else {

			nodeVar5 = 0.0;

		}

		let nodeConst17 = ( vec3<f32>( f32( m ) ) * ( vec3<f32>( ( 3.141592653589793 - nodeVar2 ) ) + vec3<f32>( nodeVar3, nodeVar4, nodeVar5 ) ) );
		let nodeConst18 = ( ( ( vec3<f32>( 5.4856e-13, 4.4201e-13, 5.2481e-13 ) * sqrt( ( vec3<f32>( 4327800000.0, 9304600000.0, 6612100000.0 ) * vec3<f32>( 6.283185307179586 ) ) ) ) * cos( ( ( vec3<f32>( 1681000.0, 1795300.0, 2208400.0 ) * vec3<f32>( nodeConst16 ) ) + nodeConst17 ) ) ) * exp( ( vec3<f32>( ( - ( nodeConst16 * nodeConst16 ) ) ) * vec3<f32>( 4327800000.0, 9304600000.0, 6612100000.0 ) ) ) );
		nodeVar0 = ( nodeVar0 + ( nodeVar1 * ( ( mat3x3<f32>( 3.2404542, -0.969266, 0.0556434, -1.5371385, 1.8760108, -0.2040259, -0.4985314, 0.041556, 1.0572252 ) * ( vec3<f32>( ( nodeConst18.x + ( ( 1.6440828550896444e-8 * cos( ( ( nodeConst16 * 2239900.0 ) + nodeConst17.x ) ) ) * exp( ( ( nodeConst16 * nodeConst16 ) * -4528200000.0 ) ) ) ), nodeConst18.y, nodeConst18.z ) / vec3<f32>( 1.0685e-7 ) ) ) * vec3<f32>( 2.0 ) ) ) );

	}


	return max( nodeVar0, vec3<f32>( 0.0, 0.0, 0.0 ) );

}


fn Schlick_to_F0 ( f : vec3<f32>, f90 : f32, dotVH : f32 ) -> vec3<f32> {

	

	let nodeConst0 = clamp( ( 1.0 - dotVH ), 0.0, 1.0 );
	let nodeConst1 = ( nodeConst0 * nodeConst0 );
	let nodeConst2 = clamp( ( ( nodeConst0 * nodeConst1 ) * nodeConst1 ), 0.0, 0.9999 );

	return ( ( f - ( vec3<f32>( f90 ) * vec3<f32>( nodeConst2 ) ) ) / vec3<f32>( ( 1.0 - nodeConst2 ) ) );

}


fn V_GGX_SmithCorrelated_Anisotropic ( alphaT : f32, alphaB : f32, dotTV : f32, dotBV : f32, dotTL : f32, dotBL : f32, dotNV : f32, dotNL : f32 ) -> f32 {

	


	return ( 0.5 / max( ( ( dotNL * length( vec3<f32>( ( alphaT * dotTV ), ( alphaB * dotBV ), dotNV ) ) ) + ( dotNV * length( vec3<f32>( ( alphaT * dotTL ), ( alphaB * dotBL ), dotNL ) ) ) ), 0.000001 ) );

}


fn D_GGX_Anisotropic ( alphaT : f32, alphaB : f32, dotNH : f32, dotTH : f32, dotBH : f32 ) -> f32 {

	

	let nodeConst0 = ( alphaT * alphaB );
	let nodeConst1 = vec3<f32>( ( alphaB * dotTH ), ( alphaT * dotBH ), ( nodeConst0 * dotNH ) );
	let nodeConst2 = ( nodeConst0 / dot( nodeConst1, nodeConst1 ) );

	return ( 0.3183098861837907 * ( nodeConst0 * ( nodeConst2 * nodeConst2 ) ) );

}




@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) v_positionViewDirection : vec3<f32>,
	@location( 3 ) nodeVarying6 : vec2<f32> ) -> OutputStruct {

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
	Retroreflectivity = object.nodeUniform9;
	Iridescence = object.nodeUniform10;
	IridescenceIOR = object.nodeUniform11;
	IridescenceThickness = object.nodeUniform12;
	nodeVar0 = object.nodeUniform13;
	Anisotropy = length( nodeVar0 );

	if ( ( Anisotropy == 0.0 ) ) {

		nodeVar0 = vec2<f32>( 1.0, 0.0 );
		

	} else {

		nodeVar0 = ( nodeVar0 / vec2<f32>( Anisotropy ) );
		Anisotropy = clamp( Anisotropy, 0.0, 1.0 );
		

	}

	AlphaT = mix( ( Roughness * Roughness ), 1.0, ( Anisotropy * Anisotropy ) );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	let nodeConst2 = cross( - dpdy( v_positionView ), normalView );
	let nodeConst3 = dpdx( nodeVarying6 );
	let nodeConst4 = cross( normalView, dpdx( v_positionView ) );
	let nodeConst5 = - dpdy( nodeVarying6 );
	let nodeConst6 = ( ( nodeConst2 * vec3<f32>( nodeConst3.x ) ) + ( nodeConst4 * vec3<f32>( nodeConst5.x ) ) );
	let nodeConst7 = ( ( nodeConst2 * vec3<f32>( nodeConst3.y ) ) + ( nodeConst4 * vec3<f32>( nodeConst5.y ) ) );
	let nodeConst8 = max( dot( nodeConst6, nodeConst6 ), dot( nodeConst7, nodeConst7 ) );

	if ( ( nodeConst8 == 0.0 ) ) {

		nodeVar1 = 0.0;

	} else {

		nodeVar1 = inverseSqrt( nodeConst8 );

	}

	tangentViewFrame = ( nodeConst6 * vec3<f32>( nodeVar1 ) );
	tangentView = tangentViewFrame;
	bitangentViewFrame = ( nodeConst7 * nodeVar1 );
	bitangentView = bitangentViewFrame;
	TBNViewMatrix = mat3x3<f32>( tangentView, bitangentView, normalView );
	AnisotropyT = ( ( TBNViewMatrix[ 0u ] * vec3<f32>( nodeVar0.x ) ) + ( TBNViewMatrix[ 1u ] * vec3<f32>( nodeVar0.y ) ) );
	AnisotropyB = ( ( TBNViewMatrix[ 1u ] * vec3<f32>( nodeVar0.x ) ) - ( TBNViewMatrix[ 0u ] * vec3<f32>( nodeVar0.y ) ) );
	EmissiveColor = ( object.nodeUniform15 * vec3<f32>( object.nodeUniform16 ) );
	positionViewDirection = normalize( v_positionViewDirection );
	nodeVar2 = textureSample( nodeUniform17, nodeUniform17_sampler, vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ).xy;
	let dfg = nodeVar2;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	singleScatteringDielectric = vec3<f32>( 0.0, 0.0, 0.0 );
	multiScatteringDielectric = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst9 = clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 );
	let nodeConst10 = evalIridescence( 1.0, IridescenceIOR, nodeConst9, IridescenceThickness, SpecularColor );
	let nodeConst11 = mix( SpecularColor, Schlick_to_F0( nodeConst10, 1.0, nodeConst9 ), Iridescence );
	let nodeConst12 = ( ( nodeConst11 * vec3<f32>( dfg.x ) ) + vec3<f32>( ( SpecularF90 * dfg.y ) ) );
	singleScatteringDielectric = ( singleScatteringDielectric + nodeConst12 );
	let nodeConst13 = ( nodeConst11 + ( ( vec3<f32>( 1.0 ) - nodeConst11 ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst14 = ( 1.0 - ( dfg.x + dfg.y ) );
	multiScatteringDielectric = ( multiScatteringDielectric + ( ( ( nodeConst12 * nodeConst13 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst14 ) * nodeConst13 ) ) ) * vec3<f32>( nodeConst14 ) ) );
	let nodeConst15 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform19 - render.nodeUniform20 ), 0.0 ) ).xyz );
	nodeVar3 = ( vec3<f32>( clamp( dot( normalView, nodeConst15 ), 0.0, 1.0 ) ) * render.nodeUniform21 );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst16 = clamp( dot( positionViewDirection, normalize( ( nodeConst15 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst17 = exp2( ( ( ( nodeConst16 * -5.55473 ) - 6.98316 ) * nodeConst16 ) );
	let nodeConst18 = reflect( ( - positionViewDirection ), normalView );
	let nodeConst19 = clamp( dot( nodeConst18, normalize( ( nodeConst15 + nodeConst18 ) ) ), 0.0, 1.0 );
	let nodeConst20 = exp2( ( ( ( nodeConst19 * -5.55473 ) - 6.98316 ) * nodeConst19 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar3 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - mix( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst17 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst17 ) ) ), ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst20 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst20 ) ) ), clamp( Retroreflectivity, 0.0, 1.0 ) ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst21 = normalize( ( nodeConst15 + positionViewDirection ) );
	let nodeConst22 = clamp( dot( positionViewDirection, nodeConst21 ), 0.0, 1.0 );
	let nodeConst23 = exp2( ( ( ( nodeConst22 * -5.55473 ) - 6.98316 ) * nodeConst22 ) );
	let nodeConst24 = evalIridescence( 1.0, IridescenceIOR, nodeConst9, IridescenceThickness, DiffuseColor.xyz );
	let nodeConst25 = mix( nodeConst10, nodeConst24, Metalness );
	let nodeConst26 = max( Roughness, 0.045 );
	let nodeConst27 = ( nodeConst26 * nodeConst26 );
	let nodeConst28 = max( AlphaT, nodeConst27 );
	let nodeConst29 = normalize( ( nodeConst15 + nodeConst18 ) );
	let nodeConst30 = clamp( dot( nodeConst18, nodeConst29 ), 0.0, 1.0 );
	let nodeConst31 = exp2( ( ( ( nodeConst30 * -5.55473 ) - 6.98316 ) * nodeConst30 ) );
	let nodeConst32 = max( Roughness, 0.045 );
	let nodeConst33 = ( nodeConst32 * nodeConst32 );
	let nodeConst34 = max( AlphaT, nodeConst33 );
	directSpecular = ( directSpecular + ( ( nodeVar3 * mix( ( ( mix( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst23 ) ) ) + vec3<f32>( ( 1.0 * nodeConst23 ) ) ), nodeConst25, Iridescence ) * vec3<f32>( V_GGX_SmithCorrelated_Anisotropic( nodeConst28, nodeConst27, dot( AnisotropyT, positionViewDirection ), dot( AnisotropyB, positionViewDirection ), dot( AnisotropyT, nodeConst15 ), dot( AnisotropyB, nodeConst15 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ), clamp( dot( normalView, nodeConst15 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( D_GGX_Anisotropic( nodeConst28, nodeConst27, clamp( dot( normalView, nodeConst21 ), 0.0, 1.0 ), dot( AnisotropyT, nodeConst21 ), dot( AnisotropyB, nodeConst21 ) ) ) ), ( ( mix( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst31 ) ) ) + vec3<f32>( ( 1.0 * nodeConst31 ) ) ), nodeConst25, Iridescence ) * vec3<f32>( V_GGX_SmithCorrelated_Anisotropic( nodeConst34, nodeConst33, dot( AnisotropyT, nodeConst18 ), dot( AnisotropyB, nodeConst18 ), dot( AnisotropyT, nodeConst15 ), dot( AnisotropyB, nodeConst15 ), clamp( dot( normalView, nodeConst18 ), 0.0, 1.0 ), clamp( dot( normalView, nodeConst15 ), 0.0, 1.0 ) ) ) ) * vec3<f32>( D_GGX_Anisotropic( nodeConst34, nodeConst33, clamp( dot( normalView, nodeConst29 ), 0.0, 1.0 ), dot( AnisotropyT, nodeConst29 ), dot( AnisotropyB, nodeConst29 ) ) ) ), clamp( Retroreflectivity, 0.0, 1.0 ) ) ) * multiScatteringCompensation ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar4 = ( ( irradiance * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( singleScatteringDielectric + multiScatteringDielectric ) ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar4 );
	singleScatteringMetallic = vec3<f32>( 0.0, 0.0, 0.0 );
	multiScatteringMetallic = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst35 = mix( DiffuseColor.xyz, Schlick_to_F0( nodeConst24, 1.0, nodeConst9 ), Iridescence );
	let nodeConst36 = ( ( nodeConst35 * vec3<f32>( dfg.x ) ) + vec3<f32>( ( SpecularF90 * dfg.y ) ) );
	singleScatteringMetallic = ( singleScatteringMetallic + nodeConst36 );
	let nodeConst37 = ( nodeConst35 + ( ( vec3<f32>( 1.0 ) - nodeConst35 ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst38 = ( 1.0 - ( dfg.x + dfg.y ) );
	multiScatteringMetallic = ( multiScatteringMetallic + ( ( ( nodeConst36 * nodeConst37 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst38 ) * nodeConst37 ) ) ) * vec3<f32>( nodeConst38 ) ) );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	iblIrradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst39 = ( iblIrradiance * vec3<f32>( 0.3183098861837907 ) );
	nodeVar5 = ( ( radiance * mix( singleScatteringDielectric, singleScatteringMetallic, Metalness ) ) + ( mix( multiScatteringDielectric, multiScatteringMetallic, Metalness ) * nodeConst39 ) );
	nodeVar6 = ( ( DiffuseContribution * ( vec3<f32>( 1.0 ) - ( singleScatteringDielectric + multiScatteringDielectric ) ) ) * nodeConst39 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar5 );
	indirectDiffuse = ( indirectDiffuse + nodeVar6 );
	ambientOcclusion = 1.0;
	indirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );
	indirectSpecular = ( indirectSpecular * vec3<f32>( clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst40 = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst40;

	// result

	output.color = nodeConst40;

	return output;

}
