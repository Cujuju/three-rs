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
@binding( 1 ) @group( 1 ) var nodeUniform8_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform8 : texture_2d<f32>;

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
	nodeUniform13 : vec3<f32>,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> AmbientOcclusion : f32;
var<private> Metalness : f32;
var<private> Roughness : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> IOR : f32;
var<private> SpecularColor : vec3<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> DiffuseRoughness : f32;
var<private> Clearcoat : f32;
var<private> ClearcoatRoughness : f32;
var<private> Sheen : vec3<f32>;
var<private> SheenRoughness : f32;
var<private> Iridescence : f32;
var<private> IridescenceIOR : f32;
var<private> IridescenceThickness : f32;
var<private> EmissiveColor : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> clearcoatRadiance : vec3<f32>;
var<private> clearcoatSpecularDirect : vec3<f32>;
var<private> clearcoatSpecularIndirect : vec3<f32>;
var<private> sheenSpecularDirect : vec3<f32>;
var<private> sheenSpecularIndirect : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar0 : vec2<f32>;
var<private> singleScatteringDielectric : vec3<f32>;
var<private> multiScatteringDielectric : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> clearcoatNormalView : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> directSpecular : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> irradiance : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> iblIrradiance : vec3<f32>;
var<private> nodeVar6 : vec2<f32>;
var<private> singleScatteringMetallic : vec3<f32>;
var<private> multiScatteringMetallic : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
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
	@location( 1 ) v_positionViewDirection : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	AmbientOcclusion = 0.75;
	Metalness = object.nodeUniform2;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst0 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( object.nodeUniform3, 0.045 ) + max( max( nodeConst0.x, nodeConst0.y ), nodeConst0.z ) ), 1.0 );
	IOR = 1.4;
	let nodeConst1 = ( ( IOR - 1.0 ) / ( IOR + 1.0 ) );
	let nodeConst2 = 0.9;
	SpecularColor = ( min( ( vec3<f32>( ( nodeConst1 * nodeConst1 ) ) * vec3<f32>( 0.8, 0.7, 0.6 ) ), vec3<f32>( 1.0, 1.0, 1.0 ) ) * vec3<f32>( nodeConst2 ) );
	SpecularColorBlended = mix( SpecularColor, DiffuseColor.xyz, Metalness );
	SpecularF90 = mix( nodeConst2, 1.0, Metalness );
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform2 ) ) );
	DiffuseRoughness = clamp( 0.3, 0.0, 1.0 );
	Clearcoat = 0.5;
	let nodeConst3 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	ClearcoatRoughness = min( ( max( 0.25, 0.045 ) + max( max( nodeConst3.x, nodeConst3.y ), nodeConst3.z ) ), 1.0 );
	Sheen = vec3<f32>( 0.1, 0.2, 0.3 );
	SheenRoughness = 0.35;
	Iridescence = 0.45;
	IridescenceIOR = 1.6;
	IridescenceThickness = 250.0;
	EmissiveColor = ( object.nodeUniform6 * vec3<f32>( object.nodeUniform7 ) );
	clearcoatRadiance = vec3<f32>( 0.0, 0.0, 0.0 );
	clearcoatSpecularDirect = vec3<f32>( 0.0, 0.0, 0.0 );
	clearcoatSpecularIndirect = vec3<f32>( 0.0, 0.0, 0.0 );
	sheenSpecularDirect = vec3<f32>( 0.0, 0.0, 0.0 );
	sheenSpecularIndirect = vec3<f32>( 0.0, 0.0, 0.0 );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	nodeVar0 = textureSample( nodeUniform8, nodeUniform8_sampler, vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ).xy;
	let dfg = nodeVar0;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	singleScatteringDielectric = vec3<f32>( 0.0, 0.0, 0.0 );
	multiScatteringDielectric = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst4 = clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 );
	let nodeConst5 = evalIridescence( 1.0, IridescenceIOR, nodeConst4, IridescenceThickness, SpecularColor );
	let nodeConst6 = mix( SpecularColor, Schlick_to_F0( nodeConst5, 1.0, nodeConst4 ), Iridescence );
	let nodeConst7 = ( ( nodeConst6 * vec3<f32>( dfg.x ) ) + vec3<f32>( ( SpecularF90 * dfg.y ) ) );
	singleScatteringDielectric = ( singleScatteringDielectric + nodeConst7 );
	let nodeConst8 = ( nodeConst6 + ( ( vec3<f32>( 1.0 ) - nodeConst6 ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst9 = ( 1.0 - ( dfg.x + dfg.y ) );
	multiScatteringDielectric = ( multiScatteringDielectric + ( ( ( nodeConst7 * nodeConst8 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst9 ) * nodeConst8 ) ) ) * vec3<f32>( nodeConst9 ) ) );
	let nodeConst10 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform11 - render.nodeUniform12 ), 0.0 ) ).xyz );
	nodeVar1 = ( vec3<f32>( clamp( dot( normalView, nodeConst10 ), 0.0, 1.0 ) ) * render.nodeUniform13 );
	sheenSpecularDirect = ( sheenSpecularDirect + ( nodeVar1 * ( ( Sheen * vec3<f32>( D_Charlie( SheenRoughness, clamp( dot( normalView, normalize( ( nodeConst10 + positionViewDirection ) ) ), 0.0, 1.0 ) ) ) ) * vec3<f32>( V_Neubelt( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ), clamp( dot( normalView, nodeConst10 ), 0.0, 1.0 ) ) ) ) ) );
	let nodeConst11 = ( SheenRoughness * SheenRoughness );
	let nodeConst12 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	let nodeConst13 = ( SheenRoughness * SheenRoughness );
	let nodeConst14 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	nodeVar1 = ( nodeVar1 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * max( clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst11 * 0.4573 ) ) - ( nodeConst12 * 0.8469 ) ) * clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst11 * 0.467 ) ) - ( nodeConst12 * 0.1255 ) ) ) ), 0.0, 1.0 ), clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst13 * 0.4573 ) ) - ( nodeConst14 * 0.8469 ) ) * clamp( dot( normalView, nodeConst10 ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst13 * 0.467 ) ) - ( nodeConst14 * 0.1255 ) ) ) ), 0.0, 1.0 ) ) ) ) ) );
	clearcoatNormalView = vec3<f32>( 0.0, 0.0, 1.0 );
	let nodeConst15 = normalize( ( nodeConst10 + positionViewDirection ) );
	let nodeConst16 = clamp( dot( positionViewDirection, nodeConst15 ), 0.0, 1.0 );
	let nodeConst17 = exp2( ( ( ( nodeConst16 * -5.55473 ) - 6.98316 ) * nodeConst16 ) );
	let nodeConst18 = max( ClearcoatRoughness, 0.045 );
	let nodeConst19 = ( nodeConst18 * nodeConst18 );
	clearcoatSpecularDirect = ( clearcoatSpecularDirect + ( ( vec3<f32>( clamp( dot( clearcoatNormalView, nodeConst10 ), 0.0, 1.0 ) ) * render.nodeUniform13 ) * ( ( ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst17 ) ) ) + vec3<f32>( ( 1.0 * nodeConst17 ) ) ) * vec3<f32>( V_GGX_SmithCorrelated( nodeConst19, clamp( dot( clearcoatNormalView, nodeConst10 ), 0.0, 1.0 ), clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( D_GGX( nodeConst19, clamp( dot( clearcoatNormalView, nodeConst15 ), 0.0, 1.0 ) ) ) ) ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( DiffuseRoughness <= 1e-7 ) ) {

		nodeVar2 = ( clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) ) * vec3<f32>( 0.3183098861837907 ) );

	} else {

		let nodeConst20 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		let nodeConst21 = ( 1.0 / ( ( DiffuseRoughness * 0.2877934092108062 ) + 1.0 ) );
		let nodeConst22 = clamp( dot( normalView, nodeConst10 ), 0.0, 1.0 );
		let nodeConst23 = clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 );
		let nodeConst24 = ( dot( nodeConst10, positionViewDirection ) - ( nodeConst22 * nodeConst23 ) );

		if ( ( nodeConst24 > 0.0 ) ) {

			nodeVar3 = ( nodeConst24 / max( max( nodeConst22, nodeConst23 ), 1e-7 ) );

		} else {

			nodeVar3 = nodeConst24;

		}

		let nodeConst25 = ( nodeConst21 * ( ( DiffuseRoughness * 0.07248821245692394 ) + 1.0 ) );
		let nodeConst26 = ( 1.0 - nodeConst23 );
		let nodeConst27 = ( 1.0 - nodeConst22 );
		nodeVar2 = ( ( ( ( nodeConst20 * vec3<f32>( 0.3183098861837907 ) ) * vec3<f32>( nodeConst21 ) ) * vec3<f32>( ( ( DiffuseRoughness * nodeVar3 ) + 1.0 ) ) ) + ( ( ( ( ( ( ( nodeConst20 * nodeConst20 ) * vec3<f32>( nodeConst25 ) ) / max( ( vec3<f32>( 1.0 ) - ( nodeConst20 * vec3<f32>( ( 1.0 - nodeConst25 ) ) ) ), vec3<f32>( 1e-7 ) ) ) * vec3<f32>( 0.3183098861837907 ) ) * vec3<f32>( max( ( 1.0 - ( nodeConst21 * ( ( DiffuseRoughness * ( nodeConst26 * ( ( nodeConst26 * ( ( nodeConst26 * ( ( nodeConst26 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) ) ), 1e-7 ) ) ) * vec3<f32>( max( ( 1.0 - ( nodeConst21 * ( ( DiffuseRoughness * ( nodeConst27 * ( ( nodeConst27 * ( ( nodeConst27 * ( ( nodeConst27 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) ) ), 1e-7 ) ) ) / vec3<f32>( max( ( 1.0 - nodeConst25 ), 1e-7 ) ) ) );

	}

	let nodeConst28 = clamp( dot( positionViewDirection, normalize( ( nodeConst10 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst29 = exp2( ( ( ( nodeConst28 * -5.55473 ) - 6.98316 ) * nodeConst28 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar1 * ( nodeVar2 * vec3<f32>( ( 1.0 - Metalness ) ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst29 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst29 ) ) ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst30 = normalize( ( nodeConst10 + positionViewDirection ) );
	let nodeConst31 = clamp( dot( positionViewDirection, nodeConst30 ), 0.0, 1.0 );
	let nodeConst32 = exp2( ( ( ( nodeConst31 * -5.55473 ) - 6.98316 ) * nodeConst31 ) );
	let nodeConst33 = evalIridescence( 1.0, IridescenceIOR, nodeConst4, IridescenceThickness, DiffuseColor.xyz );
	let nodeConst34 = max( Roughness, 0.045 );
	let nodeConst35 = ( nodeConst34 * nodeConst34 );
	directSpecular = ( directSpecular + ( ( nodeVar1 * ( ( mix( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst32 ) ) ) + vec3<f32>( ( 1.0 * nodeConst32 ) ) ), mix( nodeConst5, nodeConst33, Metalness ), Iridescence ) * vec3<f32>( V_GGX_SmithCorrelated( nodeConst35, clamp( dot( normalView, nodeConst10 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( D_GGX( nodeConst35, clamp( dot( normalView, nodeConst30 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	ambientOcclusion = 1.0;
	ambientOcclusion = ( ambientOcclusion * AmbientOcclusion );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( DiffuseRoughness <= 1e-7 ) ) {

		nodeVar4 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );

	} else {

		let nodeConst36 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		let nodeConst37 = ( 1.0 / ( ( DiffuseRoughness * 0.2877934092108062 ) + 1.0 ) );
		let nodeConst38 = ( 1.0 - clamp( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ), 0.0, 1.0 ) );
		let nodeConst39 = ( nodeConst37 * ( ( DiffuseRoughness * ( nodeConst38 * ( ( nodeConst38 * ( ( nodeConst38 * ( ( nodeConst38 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) );
		let nodeConst40 = ( nodeConst37 * ( ( DiffuseRoughness * 0.07248821245692394 ) + 1.0 ) );
		nodeVar4 = ( ( nodeConst36 * vec3<f32>( nodeConst39 ) ) + ( ( ( ( nodeConst36 * nodeConst36 ) * vec3<f32>( nodeConst40 ) ) / max( ( vec3<f32>( 1.0 ) - ( nodeConst36 * vec3<f32>( ( 1.0 - nodeConst40 ) ) ) ), vec3<f32>( 1e-7 ) ) ) * vec3<f32>( ( 1.0 - nodeConst39 ) ) ) );

	}

	nodeVar5 = ( ( irradiance * ( ( nodeVar4 * vec3<f32>( ( 1.0 - Metalness ) ) ) * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( singleScatteringDielectric + multiScatteringDielectric ) ) );
	let nodeConst41 = ( SheenRoughness * SheenRoughness );
	let nodeConst42 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	let nodeConst43 = clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst41 * 0.4573 ) ) - ( nodeConst42 * 0.8469 ) ) * clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst41 * 0.467 ) ) - ( nodeConst42 * 0.1255 ) ) ) ), 0.0, 1.0 );
	sheenSpecularIndirect = ( sheenSpecularIndirect + ( ( ( irradiance * Sheen ) * vec3<f32>( nodeConst43 ) ) * vec3<f32>( 0.3183098861837907 ) ) );
	nodeVar5 = ( nodeVar5 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * nodeConst43 ) ) ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar5 );
	iblIrradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst44 = ( SheenRoughness * SheenRoughness );
	let nodeConst45 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	sheenSpecularIndirect = ( sheenSpecularIndirect + ( ( ( iblIrradiance * Sheen ) * vec3<f32>( clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst44 * 0.4573 ) ) - ( nodeConst45 * 0.8469 ) ) * clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst44 * 0.467 ) ) - ( nodeConst45 * 0.1255 ) ) ) ), 0.0, 1.0 ) ) ) * vec3<f32>( 0.3183098861837907 ) ) );
	nodeVar6 = textureSample( nodeUniform8, nodeUniform8_sampler, vec2<f32>( ClearcoatRoughness, clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 ) ) ).xy;
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect + ( clearcoatRadiance * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( nodeVar6.x ) ) + vec3<f32>( ( 1.0 * nodeVar6.y ) ) ) ) );
	singleScatteringMetallic = vec3<f32>( 0.0, 0.0, 0.0 );
	multiScatteringMetallic = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst46 = mix( DiffuseColor.xyz, Schlick_to_F0( nodeConst33, 1.0, nodeConst4 ), Iridescence );
	let nodeConst47 = ( ( nodeConst46 * vec3<f32>( dfg.x ) ) + vec3<f32>( ( SpecularF90 * dfg.y ) ) );
	singleScatteringMetallic = ( singleScatteringMetallic + nodeConst47 );
	let nodeConst48 = ( nodeConst46 + ( ( vec3<f32>( 1.0 ) - nodeConst46 ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst49 = ( 1.0 - ( dfg.x + dfg.y ) );
	multiScatteringMetallic = ( multiScatteringMetallic + ( ( ( nodeConst47 * nodeConst48 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst49 ) * nodeConst48 ) ) ) * vec3<f32>( nodeConst49 ) ) );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst50 = ( iblIrradiance * vec3<f32>( 0.3183098861837907 ) );
	nodeVar7 = ( ( radiance * mix( singleScatteringDielectric, singleScatteringMetallic, Metalness ) ) + ( mix( multiScatteringDielectric, multiScatteringMetallic, Metalness ) * nodeConst50 ) );

	if ( ( DiffuseRoughness <= 1e-7 ) ) {

		nodeVar8 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );

	} else {

		let nodeConst51 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		let nodeConst52 = ( 1.0 / ( ( DiffuseRoughness * 0.2877934092108062 ) + 1.0 ) );
		let nodeConst53 = ( 1.0 - clamp( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ), 0.0, 1.0 ) );
		let nodeConst54 = ( nodeConst52 * ( ( DiffuseRoughness * ( nodeConst53 * ( ( nodeConst53 * ( ( nodeConst53 * ( ( nodeConst53 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) );
		let nodeConst55 = ( nodeConst52 * ( ( DiffuseRoughness * 0.07248821245692394 ) + 1.0 ) );
		nodeVar8 = ( ( nodeConst51 * vec3<f32>( nodeConst54 ) ) + ( ( ( ( nodeConst51 * nodeConst51 ) * vec3<f32>( nodeConst55 ) ) / max( ( vec3<f32>( 1.0 ) - ( nodeConst51 * vec3<f32>( ( 1.0 - nodeConst55 ) ) ) ), vec3<f32>( 1e-7 ) ) ) * vec3<f32>( ( 1.0 - nodeConst54 ) ) ) );

	}

	nodeVar9 = ( ( ( nodeVar8 * vec3<f32>( ( 1.0 - Metalness ) ) ) * ( vec3<f32>( 1.0 ) - ( singleScatteringDielectric + multiScatteringDielectric ) ) ) * nodeConst50 );
	let nodeConst56 = ( SheenRoughness * SheenRoughness );
	let nodeConst57 = ( 1.0 / ( SheenRoughness + 0.1 ) );
	let nodeConst58 = ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * clamp( exp( ( ( ( ( ( -1.9362 + ( SheenRoughness * 1.0678 ) ) + ( nodeConst56 * 0.4573 ) ) - ( nodeConst57 * 0.8469 ) ) * clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) + ( ( ( -0.6014 + ( SheenRoughness * 0.5538 ) ) - ( nodeConst56 * 0.467 ) ) - ( nodeConst57 * 0.1255 ) ) ) ), 0.0, 1.0 ) ) );
	nodeVar7 = ( nodeVar7 * vec3<f32>( nodeConst58 ) );
	nodeVar9 = ( nodeVar9 * vec3<f32>( nodeConst58 ) );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar7 );
	indirectDiffuse = ( indirectDiffuse + nodeVar9 );
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect * vec3<f32>( ambientOcclusion ) );
	sheenSpecularIndirect = ( sheenSpecularIndirect * vec3<f32>( ambientOcclusion ) );
	indirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );
	indirectSpecular = ( indirectSpecular * vec3<f32>( clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst59 = clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 );
	let nodeConst60 = exp2( ( ( ( nodeConst59 * -5.55473 ) - 6.98316 ) * nodeConst59 ) );
	outgoingLight = ( ( outgoingLight * ( vec3<f32>( 1.0 ) - ( vec3<f32>( Clearcoat ) * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst60 ) ) ) + vec3<f32>( ( 1.0 * nodeConst60 ) ) ) ) ) ) + ( ( clearcoatSpecularDirect + clearcoatSpecularIndirect ) * vec3<f32>( Clearcoat ) ) );
	outgoingLight = ( ( outgoingLight + sheenSpecularDirect ) + sheenSpecularIndirect );
	let nodeConst61 = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst61;

	// result

	output.color = nodeConst61;

	return output;

}
