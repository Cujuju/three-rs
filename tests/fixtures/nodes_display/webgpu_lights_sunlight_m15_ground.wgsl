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
@binding( 3 ) @group( 1 ) var nodeUniform17_sampler : sampler_comparison;
@binding( 4 ) @group( 1 ) var nodeUniform17 : texture_depth_2d;
@binding( 5 ) @group( 1 ) var nodeUniform24_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform24 : texture_cube<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform7 : f32,
	nodeUniform9 : mat4x4<f32>,
	nodeUniform25 : mat4x4<f32>,
	nodeUniform27 : f32,
	nodeUniform28 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraWorldMatrix : mat4x4<f32>,
	nodeUniform12 : vec3<f32>,
	nodeUniform11 : vec3<f32>,
	nodeUniform15 : mat4x4<f32>,
	nodeUniform14 : vec4<f32>,
	nodeUniform21 : mat4x4<f32>,
	nodeUniform20 : vec4<f32>,
	nodeUniform13 : f32,
	nodeUniform16 : f32,
	nodeUniform18 : f32,
	nodeUniform19 : vec2<f32>,
	nodeUniform22 : f32,
	nodeUniform23 : f32,
	nodeUniform29 : vec3<f32>,
	nodeUniform30 : f32,
	nodeUniform31 : f32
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
var<private> Output : vec4<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar0 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : f32;
var<private> shadowValue : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> irradiance : vec3<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> ambientOcclusion : f32;
var<private> nodeVar19 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> nodeVar20 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> nodeVar21 : vec4<f32>;

// codes
fn fn126 ( specularColor : vec3<f32>, specularF90 : f32, dfg : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( ( specularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( specularF90 * dfg.y ) ) );
	let nodeConst1 = ( specularColor + ( ( vec3<f32>( 1.0 ) - specularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst2 = ( 1.0 - ( dfg.x + dfg.y ) );

	return ( nodeConst0 + ( ( ( nodeConst0 * nodeConst1 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst2 ) * nodeConst1 ) ) ) * vec3<f32>( nodeConst2 ) ) );

}


fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn35 ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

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
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) v_positionViewDirection : vec3<f32>,
	@location( 3 ) v_positionWorld : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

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
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst1 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar0 = textureSampleLevel( nodeUniform8, nodeUniform8_sampler, nodeConst1, 0.0 ).xy;
	let dfg = nodeVar0;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst2 = normalize( ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform11, 0.0 ) ).xyz );
	shadowPositionWorld = v_positionWorld;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	nodeVar1 = vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform13 ) ) ), 1.0 );
	nodeVar2 = ( - v_positionView.z );
	shadowValue = 1.0;

	if ( ( ( nodeVar2 >= render.nodeUniform14.x ) && ( nodeVar2 < render.nodeUniform14.y ) ) ) {

		let nodeConst3 = ( render.nodeUniform15 * nodeVar1 );
		let nodeConst4 = ( nodeConst3.xyz / vec3<f32>( nodeConst3.w ) );
		let nodeConst5 = vec3<f32>( nodeConst4.x, ( 1.0 - nodeConst4.y ), ( nodeConst4.z + render.nodeUniform16 ) );

		if ( ( ( ( ( ( nodeConst5.x >= 0.0 ) && ( nodeConst5.x <= 1.0 ) ) && ( nodeConst5.y >= 0.0 ) ) && ( nodeConst5.y <= 1.0 ) ) && ( nodeConst5.z <= 1.0 ) ) ) {

			let nodeConst6 = ( fn33( fragCoord.xy ) * 6.28318530718 );
			let nodeConst7 = ( vec2<f32>( render.nodeUniform18 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform19 ) );
			let nodeConst8 = ( nodeConst5.xy + ( fn35( 0, 5, nodeConst6 ) * nodeConst7 ) );
			nodeVar4 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst8, nodeConst5.z );
			let nodeConst9 = ( nodeConst5.xy + ( fn35( 1, 5, nodeConst6 ) * nodeConst7 ) );
			nodeVar5 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst9, nodeConst5.z );
			let nodeConst10 = ( nodeConst5.xy + ( fn35( 2, 5, nodeConst6 ) * nodeConst7 ) );
			nodeVar6 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst10, nodeConst5.z );
			let nodeConst11 = ( nodeConst5.xy + ( fn35( 3, 5, nodeConst6 ) * nodeConst7 ) );
			nodeVar7 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst11, nodeConst5.z );
			let nodeConst12 = ( nodeConst5.xy + ( fn35( 4, 5, nodeConst6 ) * nodeConst7 ) );
			nodeVar8 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst12, nodeConst5.z );
			nodeVar3 = ( ( ( ( ( nodeVar4 + nodeVar5 ) + nodeVar6 ) + nodeVar7 ) + nodeVar8 ) * 0.2 );

		} else {

			nodeVar3 = 1.0;

		}

		shadowValue = mix( nodeVar3, shadowValue, smoothstep( render.nodeUniform14.z, render.nodeUniform14.y, nodeVar2 ) );
		

	}


	if ( ( ( nodeVar2 >= render.nodeUniform20.x ) && ( nodeVar2 < render.nodeUniform20.y ) ) ) {

		let nodeConst13 = ( render.nodeUniform21 * nodeVar1 );
		let nodeConst14 = ( nodeConst13.xyz / vec3<f32>( nodeConst13.w ) );
		let nodeConst15 = vec3<f32>( nodeConst14.x, ( 1.0 - nodeConst14.y ), ( nodeConst14.z + render.nodeUniform22 ) );

		if ( ( ( ( ( ( nodeConst15.x >= 0.0 ) && ( nodeConst15.x <= 1.0 ) ) && ( nodeConst15.y >= 0.0 ) ) && ( nodeConst15.y <= 1.0 ) ) && ( nodeConst15.z <= 1.0 ) ) ) {

			let nodeConst16 = ( fn33( fragCoord.xy ) * 6.28318530718 );
			let nodeConst17 = ( vec2<f32>( render.nodeUniform18 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform19 ) );
			let nodeConst18 = ( nodeConst15.xy + ( fn35( 0, 5, nodeConst16 ) * nodeConst17 ) );
			nodeVar10 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst18, nodeConst15.z );
			let nodeConst19 = ( nodeConst15.xy + ( fn35( 1, 5, nodeConst16 ) * nodeConst17 ) );
			nodeVar11 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst19, nodeConst15.z );
			let nodeConst20 = ( nodeConst15.xy + ( fn35( 2, 5, nodeConst16 ) * nodeConst17 ) );
			nodeVar12 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst20, nodeConst15.z );
			let nodeConst21 = ( nodeConst15.xy + ( fn35( 3, 5, nodeConst16 ) * nodeConst17 ) );
			nodeVar13 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst21, nodeConst15.z );
			let nodeConst22 = ( nodeConst15.xy + ( fn35( 4, 5, nodeConst16 ) * nodeConst17 ) );
			nodeVar14 = textureSampleCompare( nodeUniform17, nodeUniform17_sampler, nodeConst22, nodeConst15.z );
			nodeVar9 = ( ( ( ( ( nodeVar10 + nodeVar11 ) + nodeVar12 ) + nodeVar13 ) + nodeVar14 ) * 0.2 );

		} else {

			nodeVar9 = 1.0;

		}

		shadowValue = mix( nodeVar9, shadowValue, smoothstep( render.nodeUniform20.z, render.nodeUniform20.y, nodeVar2 ) );
		

	}

	nodeVar15 = mix( 1.0, shadowValue, render.nodeUniform23 );
	nodeVar16 = ( vec3<f32>( clamp( dot( normalView, nodeConst2 ), 0.0, 1.0 ) ) * ( render.nodeUniform12 * vec3<f32>( nodeVar15 ) ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst23 = clamp( dot( positionViewDirection, normalize( ( nodeConst2 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst24 = exp2( ( ( ( nodeConst23 * -5.55473 ) - 6.98316 ) * nodeConst23 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar16 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst24 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst24 ) ) ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst25 = normalize( ( nodeConst2 + positionViewDirection ) );
	let nodeConst26 = clamp( dot( positionViewDirection, nodeConst25 ), 0.0, 1.0 );
	let nodeConst27 = exp2( ( ( ( nodeConst26 * -5.55473 ) - 6.98316 ) * nodeConst26 ) );
	let nodeConst28 = max( Roughness, 0.045 );
	let nodeConst29 = ( nodeConst28 * nodeConst28 );
	directSpecular = ( directSpecular + ( ( nodeVar16 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst27 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst27 ) ) ) * vec3<f32>( fn120( nodeConst29, clamp( dot( normalView, nodeConst2 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst29, clamp( dot( normalView, nodeConst25 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst30 = normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), normalView ), normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) ), 0.0 ) ).xyz );
	let nodeConst31 = ( object.nodeUniform25 * vec4<f32>( nodeConst30, 1.0 ) );
	let nodeConst32 = clamp( Roughness, 0.0, 1.0 );
	nodeVar17 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, vec3<f32>( ( - nodeConst31.x ), nodeConst31.yz ), ( ( object.nodeUniform27 * nodeConst32 ) * ( 2.0 - nodeConst32 ) ) );
	radiance = ( radiance + ( nodeVar17.xyz * vec3<f32>( object.nodeUniform28 ) ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst33 = ( object.nodeUniform25 * vec4<f32>( normalWorld, 1.0 ) );
	let nodeConst34 = clamp( 1.0, 0.0, 1.0 );
	nodeVar18 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, vec3<f32>( ( - nodeConst33.x ), nodeConst33.yz ), ( ( object.nodeUniform27 * nodeConst34 ) * ( 2.0 - nodeConst34 ) ) );
	irradiance = ( irradiance + ( ( nodeVar18.xyz * vec3<f32>( 3.141592653589793 ) ) * vec3<f32>( object.nodeUniform28 ) ) );
	ambientOcclusion = 1.0;
	nodeVar19 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar19 );
	nodeVar20 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar20 );
	let nodeConst35 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst35 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst35 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst35 ) ), vec3<f32>( nodeConst35 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	Output = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	nodeVar21 = vec4<f32>( mix( Output.xyz, render.nodeUniform29, smoothstep( render.nodeUniform30, render.nodeUniform31, ( - v_positionView.z ) ) ), Output.w );
	let nodeConst36 = nodeVar21;
	Output = nodeConst36;

	// result

	output.color = nodeConst36;

	return output;

}
