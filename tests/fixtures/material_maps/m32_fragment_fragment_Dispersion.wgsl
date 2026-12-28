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
@binding( 1 ) @group( 1 ) var nodeUniform18_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform18 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform19_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform19 : texture_2d<f32>;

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
	nodeUniform10 : vec3<f32>,
	nodeUniform11 : f32,
	nodeUniform14 : mat4x4<f32>,
	nodeUniform16 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform22 : vec3<f32>,
	nodeUniform20 : vec3<f32>,
	nodeUniform21 : vec3<f32>,
	cameraPosition : vec3<f32>,
	nodeUniform17 : vec2<f32>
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
var<private> Transmission : f32;
var<private> Thickness : f32;
var<private> AttenuationDistance : f32;
var<private> AttenuationColor : vec3<f32>;
var<private> Dispersion : f32;
var<private> EmissiveColor : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> singleScatteringDielectric : vec3<f32>;
var<private> multiScatteringDielectric : vec3<f32>;
var<private> nodeVar13 : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> nodeVar14 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> singleScatteringMetallic : vec3<f32>;
var<private> multiScatteringMetallic : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> iblIrradiance : vec3<f32>;
var<private> nodeVar15 : vec3<f32>;
var<private> nodeVar16 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn getVolumeTransmissionRay ( n : vec3<f32>, v : vec3<f32>, thickness : f32, ior : f32, modelMatrix : mat4x4<f32> ) -> vec3<f32> {

	


	return ( normalize( refract( ( - v ), normalize( n ), ( 1.0 / ior ) ) ) * ( vec3<f32>( thickness ) * vec3<f32>( length( modelMatrix[ 0u ].xyz ), length( modelMatrix[ 1u ].xyz ), length( modelMatrix[ 2u ].xyz ) ) ) );

}


fn applyIorToRoughness ( roughness : f32, ior : f32 ) -> f32 {

	


	return ( roughness * clamp( ( ( ior * 2.0 ) - 2.0 ), 0.0, 1.0 ) );

}


fn volumeAttenuation ( transmissionDistance : f32, attenuationColor : vec3<f32>, attenuationDistance : f32 ) -> vec3<f32> {

	


	if ( ( attenuationDistance != 0.0 ) ) {

		return exp( ( ( - ( ( - log( attenuationColor ) ) / vec3<f32>( attenuationDistance ) ) ) * vec3<f32>( transmissionDistance ) ) );

	}


	return vec3<f32>( 1.0, 1.0, 1.0 );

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
	@location( 1 ) v_positionWorld : vec3<f32>,
	@location( 2 ) v_positionViewDirection : vec3<f32> ) -> OutputStruct {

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
	Transmission = 0.95;
	Thickness = 0.15;
	AttenuationDistance = 3.0;
	AttenuationColor = vec3<f32>( 0.9, 0.8, 0.7 );
	Dispersion = object.nodeUniform9;
	EmissiveColor = ( object.nodeUniform10 * vec3<f32>( object.nodeUniform11 ) );
	nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );
	nodeVar1 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < 3; i ++ ) {

		NORMAL_normalView = normalViewGeometry;
		normalView = NORMAL_normalView;
		normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
		let nodeConst2 = ( ( IOR - 1.0 ) * ( Dispersion * 0.025 ) );
		let nodeConst3 = getVolumeTransmissionRay( normalWorld, normalize( ( render.cameraPosition - v_positionWorld ) ), Thickness, vec3<f32>( ( IOR - nodeConst2 ), IOR, ( IOR + nodeConst2 ) )[ i ], object.nodeUniform16 );
		let nodeConst4 = ( render.cameraProjectionMatrix * ( render.cameraViewMatrix * vec4<f32>( ( v_positionWorld + nodeConst3 ), 1.0 ) ) );
		nodeVar2 = ( nodeConst4.xy / vec2<f32>( nodeConst4.w ) );
		nodeVar2 = ( nodeVar2 + vec2<f32>( 1.0 ) );
		nodeVar2 = ( nodeVar2 / vec2<f32>( 2.0 ) );
		nodeVar2 = vec2<f32>( nodeVar2.x, ( 1.0 - nodeVar2.y ) );
		let cameraViewport = vec4<f32>( 0.0, 0.0, render.nodeUniform17.x, render.nodeUniform17.y );
		let nodeConst5 = ( ( ( nodeVar2 * cameraViewport.zw ) + cameraViewport.xy ) / render.nodeUniform17 );
		let nodeConst6 = ( log2( cameraViewport.z ) * applyIorToRoughness( Roughness, vec3<f32>( ( IOR - nodeConst2 ), IOR, ( IOR + nodeConst2 ) )[ i ] ) );
		let nodeConst7 = vec4<f32>( vec2<f32>( textureDimensions( nodeUniform18, i32( nodeConst6 ) ) ), vec2<f32>( textureDimensions( nodeUniform18, i32( ( nodeConst6 + 1.0 ) ) ) ) );
		let nodeConst8 = ( ( vec4<f32>( vec3<f32>( nodeConst5, 0.0 ), 1.0 ).xyxy * nodeConst7 ) + vec4<f32>( 0.5 ) );
		let nodeConst9 = fract( nodeConst8 );
		let nodeConst10 = ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst9 * ( nodeConst9 * ( ( vec4<f32>( 3.0 ) * nodeConst9 ) - vec4<f32>( 6.0 ) ) ) ) + vec4<f32>( 4.0 ) ) );
		let nodeConst11 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst9 * ( ( nodeConst9 * ( ( - nodeConst9 ) + vec4<f32>( 3.0 ) ) ) - vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst10 );
		let nodeConst12 = floor( nodeConst8 );
		let nodeConst13 = ( vec4<f32>( 1.0 ) / nodeConst7 );
		let nodeConst14 = ( ( ( nodeConst12 + ( vec4<f32>( -1.0 ) + ( nodeConst10 / nodeConst11 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst13 );
		let nodeConst15 = floor( nodeConst6 );
		nodeVar3 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst14.xy, nodeConst15 );
		let nodeConst16 = ( vec4<f32>( 0.16666666666666666 ) * pow( nodeConst9, vec4<f32>( 3.0 ) ) );
		let nodeConst17 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst9 * ( ( nodeConst9 * ( ( vec4<f32>( -3.0 ) * nodeConst9 ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst16 );
		let nodeConst18 = ( ( ( nodeConst12 + ( vec4<f32>( 1.0 ) + ( nodeConst16 / nodeConst17 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst13 );
		nodeVar4 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, vec2<f32>( nodeConst18.xy.x, nodeConst14.xy.y ), nodeConst15 );
		nodeVar5 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, vec2<f32>( nodeConst14.xy.x, nodeConst18.xy.y ), nodeConst15 );
		nodeVar6 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst18.xy, nodeConst15 );
		let nodeConst19 = ceil( nodeConst6 );
		nodeVar7 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst14.zw, nodeConst19 );
		nodeVar8 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, vec2<f32>( nodeConst18.zw.x, nodeConst14.zw.y ), nodeConst19 );
		nodeVar9 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, vec2<f32>( nodeConst14.zw.x, nodeConst18.zw.y ), nodeConst19 );
		nodeVar10 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst18.zw, nodeConst19 );
		let nodeConst20 = mix( ( ( vec4<f32>( nodeConst11.xy.y ) * ( ( vec4<f32>( nodeConst11.xy.x ) * nodeVar3 ) + ( vec4<f32>( nodeConst17.xy.x ) * nodeVar4 ) ) ) + ( vec4<f32>( nodeConst17.xy.y ) * ( ( vec4<f32>( nodeConst11.xy.x ) * nodeVar5 ) + ( vec4<f32>( nodeConst17.xy.x ) * nodeVar6 ) ) ) ), ( ( vec4<f32>( nodeConst11.zw.y ) * ( ( vec4<f32>( nodeConst11.zw.x ) * nodeVar7 ) + ( vec4<f32>( nodeConst17.zw.x ) * nodeVar8 ) ) ) + ( vec4<f32>( nodeConst17.zw.y ) * ( ( vec4<f32>( nodeConst11.zw.x ) * nodeVar9 ) + ( vec4<f32>( nodeConst17.zw.x ) * nodeVar10 ) ) ) ), fract( nodeConst6 ) );
		nodeVar0[ i ] = nodeConst20[ i ];
		nodeVar0.w = ( nodeVar0.w + nodeConst20.w );
		nodeVar1[ i ] = ( DiffuseContribution[ i ] * volumeAttenuation( length( nodeConst3 ), AttenuationColor, AttenuationDistance )[ i ] );

	}

	nodeVar0.w = ( nodeVar0.w / 3.0 );
	nodeVar11 = textureSample( nodeUniform19, nodeUniform19_sampler, vec2<f32>( Roughness, clamp( dot( normalWorld, normalize( ( render.cameraPosition - v_positionWorld ) ) ), 0.0, 1.0 ) ) ).xy;
	let nodeConst21 = vec4<f32>( ( ( vec3<f32>( 1.0 ) - ( ( SpecularColorBlended * vec3<f32>( nodeVar11.x ) ) + vec3<f32>( ( SpecularF90 * nodeVar11.y ) ) ) ) * ( nodeVar1 * nodeVar0.xyz ) ), ( 1.0 - ( ( 1.0 - nodeVar0.w ) * ( ( ( nodeVar1.x + nodeVar1.y ) + nodeVar1.z ) / 3.0 ) ) ) );
	DiffuseColor.w = ( DiffuseColor.w * mix( 1.0, nodeConst21.w, Transmission ) );
	positionViewDirection = normalize( v_positionViewDirection );
	nodeVar12 = textureSample( nodeUniform19, nodeUniform19_sampler, vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ).xy;
	let dfg = nodeVar12;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	singleScatteringDielectric = vec3<f32>( 0.0, 0.0, 0.0 );
	multiScatteringDielectric = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst22 = ( ( SpecularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( SpecularF90 * dfg.y ) ) );
	singleScatteringDielectric = ( singleScatteringDielectric + nodeConst22 );
	let nodeConst23 = ( SpecularColor + ( ( vec3<f32>( 1.0 ) - SpecularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst24 = ( 1.0 - ( dfg.x + dfg.y ) );
	multiScatteringDielectric = ( multiScatteringDielectric + ( ( ( nodeConst22 * nodeConst23 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst24 ) * nodeConst23 ) ) ) * vec3<f32>( nodeConst24 ) ) );
	let nodeConst25 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform20 - render.nodeUniform21 ), 0.0 ) ).xyz );
	nodeVar13 = ( vec3<f32>( clamp( dot( normalView, nodeConst25 ), 0.0, 1.0 ) ) * render.nodeUniform22 );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst26 = clamp( dot( positionViewDirection, normalize( ( nodeConst25 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst27 = exp2( ( ( ( nodeConst26 * -5.55473 ) - 6.98316 ) * nodeConst26 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar13 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst27 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst27 ) ) ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst28 = normalize( ( nodeConst25 + positionViewDirection ) );
	let nodeConst29 = clamp( dot( positionViewDirection, nodeConst28 ), 0.0, 1.0 );
	let nodeConst30 = exp2( ( ( ( nodeConst29 * -5.55473 ) - 6.98316 ) * nodeConst29 ) );
	let nodeConst31 = max( Roughness, 0.045 );
	let nodeConst32 = ( nodeConst31 * nodeConst31 );
	directSpecular = ( directSpecular + ( ( nodeVar13 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst30 ) ) ) + vec3<f32>( ( 1.0 * nodeConst30 ) ) ) * vec3<f32>( V_GGX_SmithCorrelated( nodeConst32, clamp( dot( normalView, nodeConst25 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( D_GGX( nodeConst32, clamp( dot( normalView, nodeConst28 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar14 = ( ( irradiance * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( singleScatteringDielectric + multiScatteringDielectric ) ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar14 );
	singleScatteringMetallic = vec3<f32>( 0.0, 0.0, 0.0 );
	multiScatteringMetallic = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst33 = ( ( DiffuseColor.xyz * vec3<f32>( dfg.x ) ) + vec3<f32>( ( SpecularF90 * dfg.y ) ) );
	singleScatteringMetallic = ( singleScatteringMetallic + nodeConst33 );
	let nodeConst34 = ( DiffuseColor.xyz + ( ( vec3<f32>( 1.0 ) - DiffuseColor.xyz ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst35 = ( 1.0 - ( dfg.x + dfg.y ) );
	multiScatteringMetallic = ( multiScatteringMetallic + ( ( ( nodeConst33 * nodeConst34 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst35 ) * nodeConst34 ) ) ) * vec3<f32>( nodeConst35 ) ) );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	iblIrradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst36 = ( iblIrradiance * vec3<f32>( 0.3183098861837907 ) );
	nodeVar15 = ( ( radiance * mix( singleScatteringDielectric, singleScatteringMetallic, Metalness ) ) + ( mix( multiScatteringDielectric, multiScatteringMetallic, Metalness ) * nodeConst36 ) );
	nodeVar16 = ( ( DiffuseContribution * ( vec3<f32>( 1.0 ) - ( singleScatteringDielectric + multiScatteringDielectric ) ) ) * nodeConst36 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar15 );
	indirectDiffuse = ( indirectDiffuse + nodeVar16 );
	ambientOcclusion = 1.0;
	indirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );
	indirectSpecular = ( indirectSpecular * vec3<f32>( clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 ) ) );
	totalDiffuse = mix( vec4<f32>( ( directDiffuse + indirectDiffuse ), 1.0 ), nodeConst21, Transmission ).xyz;
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst37 = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst37;

	// result

	output.color = nodeConst37;

	return output;

}
