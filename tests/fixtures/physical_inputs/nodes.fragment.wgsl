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

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform10 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : vec3<f32>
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
var<private> sheenSpecularDirect : vec3<f32>;
var<private> sheenSpecularIndirect : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar0 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> clearcoatNormalView : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn138 ( outsideIOR : f32, eta2 : f32, cosTheta1 : f32, thinFilmThickness : f32, baseF0 : vec3<f32> ) -> vec3<f32> {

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


fn fn127 ( f : vec3<f32>, f90 : f32, dotVH : f32 ) -> vec3<f32> {

	

	let nodeConst0 = clamp( ( 1.0 - dotVH ), 0.0, 1.0 );
	let nodeConst1 = ( nodeConst0 * nodeConst0 );
	let nodeConst2 = clamp( ( ( nodeConst0 * nodeConst1 ) * nodeConst1 ), 0.0, 0.9999 );

	return ( ( f - ( vec3<f32>( f90 ) * vec3<f32>( nodeConst2 ) ) ) / vec3<f32>( ( 1.0 - nodeConst2 ) ) );

}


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


fn fn120 ( alpha : f32, dotNL : f32, dotNV : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );

	return ( 0.5 / max( ( ( dotNL * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNV * dotNV ) ) ) ) ) + ( dotNV * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNL * dotNL ) ) ) ) ) ), 0.000001 ) );

}


fn fn122 ( alpha : f32, dotNH : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );
	let nodeConst1 = ( 1.0 - ( ( dotNH * dotNH ) * ( 1.0 - nodeConst0 ) ) );

	return ( ( nodeConst0 / ( nodeConst1 * nodeConst1 ) ) * 0.3183098861837907 );

}


fn fn118 ( mu : f32, roughness : f32, A : f32 ) -> f32 {

	

	let nodeConst0 = ( 1.0 - mu );

	return ( A * ( ( roughness * ( nodeConst0 * ( ( nodeConst0 * ( ( nodeConst0 * ( ( nodeConst0 * 0.0714429953 ) - 0.332181442 ) ) + 0.491881867 ) ) + 0.0571085289 ) ) ) + 1.0 ) );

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
fn main( @location( 0 ) v_positionViewDirection : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32> ) -> OutputStruct {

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
	ClearcoatRoughness = min( ( max( object.nodeUniform6, 0.045 ) + max( max( nodeConst3.x, nodeConst3.y ), nodeConst3.z ) ), 1.0 );
	Sheen = vec3<f32>( 0.1, 0.2, 0.3 );
	SheenRoughness = 0.35;
	Iridescence = 0.45;
	IridescenceIOR = 1.6;
	IridescenceThickness = 250.0;
	EmissiveColor = ( object.nodeUniform7 * vec3<f32>( object.nodeUniform8 ) );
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
	sheenSpecularDirect = vec3<f32>( 0.0, 0.0, 0.0 );
	sheenSpecularIndirect = vec3<f32>( 0.0, 0.0, 0.0 );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst4 = clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 );
	let nodeConst5 = vec2<f32>( Roughness, nodeConst4 );
	nodeVar0 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst5, 0.0 ).xy;
	let dfg = nodeVar0;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	let nodeConst6 = clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 );
	let nodeConst7 = fn138( 1.0, IridescenceIOR, nodeConst6, IridescenceThickness, SpecularColor );
	totalScatteringDielectric = fn126( mix( SpecularColor, fn127( nodeConst7, 1.0, nodeConst6 ), Iridescence ), SpecularF90, dfg );
	let nodeConst8 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform12 - render.nodeUniform13 ), 0.0 ) ).xyz );
	nodeVar1 = ( vec3<f32>( clamp( dot( normalView, nodeConst8 ), 0.0, 1.0 ) ) * render.nodeUniform14 );
	sheenSpecularDirect = ( sheenSpecularDirect + ( nodeVar1 * ( ( Sheen * vec3<f32>( fn124( SheenRoughness, clamp( dot( normalView, normalize( ( nodeConst8 + positionViewDirection ) ) ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn125( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ), clamp( dot( normalView, nodeConst8 ), 0.0, 1.0 ) ) ) ) ) );
	nodeVar1 = ( nodeVar1 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * max( fn139( normalView, positionViewDirection, SheenRoughness ), fn139( normalView, nodeConst8, SheenRoughness ) ) ) ) ) );
	clearcoatNormalView = vec3<f32>( 0.0, 0.0, 1.0 );
	let nodeConst9 = normalize( ( nodeConst8 + positionViewDirection ) );
	let nodeConst10 = clamp( dot( positionViewDirection, nodeConst9 ), 0.0, 1.0 );
	let nodeConst11 = exp2( ( ( ( nodeConst10 * -5.55473 ) - 6.98316 ) * nodeConst10 ) );
	let nodeConst12 = max( ClearcoatRoughness, 0.045 );
	let nodeConst13 = ( nodeConst12 * nodeConst12 );
	clearcoatSpecularDirect = ( clearcoatSpecularDirect + ( ( vec3<f32>( clamp( dot( clearcoatNormalView, nodeConst8 ), 0.0, 1.0 ) ) * render.nodeUniform14 ) * ( ( ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst11 ) ) ) + vec3<f32>( ( 1.0 * nodeConst11 ) ) ) * vec3<f32>( fn120( nodeConst13, clamp( dot( clearcoatNormalView, nodeConst8 ), 0.0, 1.0 ), clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst13, clamp( dot( clearcoatNormalView, nodeConst9 ), 0.0, 1.0 ) ) ) ) ) );

	if ( ( DiffuseRoughness <= 1e-7 ) ) {

		let nodeConst14 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		nodeVar2 = ( nodeConst14 * vec3<f32>( 0.3183098861837907 ) );

	} else {

		let nodeConst14 = clamp( DiffuseColor.xyz, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		let nodeConst15 = ( 1.0 / ( ( DiffuseRoughness * 0.2877934092108062 ) + 1.0 ) );
		let nodeConst16 = clamp( dot( normalView, nodeConst8 ), 0.0, 1.0 );
		let nodeConst17 = clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 );
		let nodeConst18 = ( dot( nodeConst8, positionViewDirection ) - ( nodeConst16 * nodeConst17 ) );

		if ( ( nodeConst18 > 0.0 ) ) {

			nodeVar3 = ( nodeConst18 / max( max( nodeConst16, nodeConst17 ), 1e-7 ) );

		} else {

			nodeVar3 = nodeConst18;

		}

		let nodeConst19 = ( nodeConst15 * ( ( DiffuseRoughness * 0.07248821245692394 ) + 1.0 ) );
		nodeVar2 = ( ( ( ( nodeConst14 * vec3<f32>( 0.3183098861837907 ) ) * vec3<f32>( nodeConst15 ) ) * vec3<f32>( ( ( DiffuseRoughness * nodeVar3 ) + 1.0 ) ) ) + ( ( ( ( ( ( ( nodeConst14 * nodeConst14 ) * vec3<f32>( nodeConst19 ) ) / max( ( vec3<f32>( 1.0 ) - ( nodeConst14 * vec3<f32>( ( 1.0 - nodeConst19 ) ) ) ), vec3<f32>( 1e-7 ) ) ) * vec3<f32>( 0.3183098861837907 ) ) * vec3<f32>( max( ( 1.0 - fn118( nodeConst17, DiffuseRoughness, nodeConst15 ) ), 1e-7 ) ) ) * vec3<f32>( max( ( 1.0 - fn118( nodeConst16, DiffuseRoughness, nodeConst15 ) ), 1e-7 ) ) ) / vec3<f32>( max( ( 1.0 - nodeConst19 ), 1e-7 ) ) ) );

	}

	let nodeConst20 = clamp( dot( positionViewDirection, normalize( ( nodeConst8 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst21 = exp2( ( ( ( nodeConst20 * -5.55473 ) - 6.98316 ) * nodeConst20 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar1 * ( nodeVar2 * vec3<f32>( ( 1.0 - Metalness ) ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst21 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst21 ) ) ) ) ) );
	let nodeConst22 = normalize( ( nodeConst8 + positionViewDirection ) );
	let nodeConst23 = clamp( dot( positionViewDirection, nodeConst22 ), 0.0, 1.0 );
	let nodeConst24 = exp2( ( ( ( nodeConst23 * -5.55473 ) - 6.98316 ) * nodeConst23 ) );
	let nodeConst25 = fn138( 1.0, IridescenceIOR, nodeConst6, IridescenceThickness, DiffuseColor.xyz );
	let nodeConst26 = max( Roughness, 0.045 );
	let nodeConst27 = ( nodeConst26 * nodeConst26 );
	directSpecular = ( directSpecular + ( ( nodeVar1 * ( ( mix( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst24 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst24 ) ) ), mix( nodeConst7, nodeConst25, Metalness ), Iridescence ) * vec3<f32>( fn120( nodeConst27, clamp( dot( normalView, nodeConst8 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst27, clamp( dot( normalView, nodeConst22 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	ambientOcclusion = ( ambientOcclusion * AmbientOcclusion );
	nodeVar4 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( ( fn119( DiffuseColor.xyz, DiffuseRoughness, nodeConst4 ) * vec3<f32>( ( 1.0 - Metalness ) ) ) * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	let nodeConst28 = fn139( normalView, positionViewDirection, SheenRoughness );
	sheenSpecularIndirect = ( sheenSpecularIndirect + ( ( ( ( irradiance * vec3<f32>( ambientOcclusion ) ) * Sheen ) * vec3<f32>( nodeConst28 ) ) * vec3<f32>( 0.3183098861837907 ) ) );
	nodeVar4 = ( nodeVar4 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * nodeConst28 ) ) ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar4 );
	let nodeConst29 = vec2<f32>( ClearcoatRoughness, clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar5 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst29, 0.0 ).xy;
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect + ( clearcoatRadiance * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( nodeVar5.x ) ) + vec3<f32>( ( 1.0 * nodeVar5.y ) ) ) ) );
	nodeVar6 = ( radiance * mix( totalScatteringDielectric, fn126( mix( DiffuseColor.xyz, fn127( nodeConst25, 1.0, nodeConst6 ), Iridescence ), SpecularF90, dfg ), Metalness ) );
	nodeVar6 = ( nodeVar6 * vec3<f32>( ( 1.0 - ( max( max( Sheen.x, Sheen.y ), Sheen.z ) * fn139( normalView, positionViewDirection, SheenRoughness ) ) ) ) );
	indirectSpecular = ( indirectSpecular + nodeVar6 );
	clearcoatSpecularIndirect = ( clearcoatSpecularIndirect * vec3<f32>( clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( ClearcoatRoughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 ) ) );
	let nodeConst30 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst30 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst30 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst30 ) ), vec3<f32>( nodeConst30 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst31 = clamp( dot( clearcoatNormalView, positionViewDirection ), 0.0, 1.0 );
	let nodeConst32 = exp2( ( ( ( nodeConst31 * -5.55473 ) - 6.98316 ) * nodeConst31 ) );
	outgoingLight = ( ( outgoingLight * ( vec3<f32>( 1.0 ) - ( vec3<f32>( Clearcoat ) * ( ( vec3<f32>( 0.04, 0.04, 0.04 ) * vec3<f32>( ( 1.0 - nodeConst32 ) ) ) + vec3<f32>( ( 1.0 * nodeConst32 ) ) ) ) ) ) + ( ( clearcoatSpecularDirect + clearcoatSpecularIndirect ) * vec3<f32>( Clearcoat ) ) );
	outgoingLight = ( ( outgoingLight + sheenSpecularDirect ) + sheenSpecularIndirect );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
