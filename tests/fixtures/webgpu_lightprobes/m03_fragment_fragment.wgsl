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
@binding( 1 ) @group( 2 ) var nodeUniform9_sampler : sampler;
@binding( 2 ) @group( 2 ) var nodeUniform9 : texture_2d<f32>;
@binding( 3 ) @group( 2 ) var nodeUniform23_sampler : sampler_comparison;
@binding( 4 ) @group( 2 ) var nodeUniform23 : texture_depth_cube;
@binding( 5 ) @group( 2 ) var nodeUniform31_sampler : sampler;
@binding( 6 ) @group( 2 ) var nodeUniform31 : texture_3d<f32>;

struct cameraViewMatricesStruct {
	value : array< mat4x4<f32>, 48 >
};
@binding( 0 ) @group( 0 )
var<uniform> cameraViewMatrices : cameraViewMatricesStruct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform6 : mat3x3<f32>,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform10 : mat4x4<f32>,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform29 : vec3<f32>
};
@binding( 0 ) @group( 2 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform13 : vec3<f32>,
	nodeUniform25 : f32,
	nodeUniform26 : f32,
	nodeUniform32 : f32,
	nodeUniform30 : f32,
	nodeUniform12 : vec3<f32>,
	nodeUniform14 : mat4x4<f32>,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform19 : vec2<f32>,
	nodeUniform20 : f32,
	nodeUniform21 : f32,
	nodeUniform22 : f32,
	nodeUniform24 : f32
};
@binding( 1 ) @group( 0 )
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
var<private> nodeVar0 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec3<f32>;
var<private> lightProbeIrradiance : vec3<f32>;
var<private> lightProbePriority : f32;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec3<f32>;
var<private> nodeVar15 : vec3<f32>;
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


fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn35 ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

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
	@location( 1 ) @interpolate(flat, either) v_cameraIndex : u32,
	@location( 2 ) v_positionViewDirection : vec3<f32>,
	@location( 3 ) v_positionView : vec3<f32>,
	@location( 4 ) v_positionWorld : vec3<f32>,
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
	EmissiveColor = ( object.nodeUniform7 * vec3<f32>( object.nodeUniform8 ) );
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
	let nodeConst1 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar0 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst1, 0.0 ).xy;
	let dfg = nodeVar0;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst2 = ( ( cameraViewMatrices.value[ v_cameraIndex ] * vec4<f32>( render.nodeUniform12, 1.0 ) ).xyz - v_positionView );
	let nodeConst3 = normalize( nodeConst2 );
	shadowPositionWorld = v_positionWorld;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * cameraViewMatrices.value[ v_cameraIndex ] ).xyz );
	let nodeConst4 = ( render.nodeUniform14 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform15 ) ) ), 1.0 ) ).xyz;
	let nodeConst5 = abs( nodeConst4 );
	nodeVar1 = 1.0;
	let nodeConst6 = max( max( nodeConst5.x, nodeConst5.y ), nodeConst5.z );

	if ( ( ( ( nodeConst6 - render.nodeUniform16 ) <= 0.0 ) && ( ( nodeConst6 - render.nodeUniform17 ) >= 0.0 ) ) ) {

		let nodeConst7 = ( render.nodeUniform18 / render.nodeUniform19.x );
		let nodeConst8 = normalize( nodeConst4 );
		let nodeConst9 = abs( nodeConst8 );

		if ( ( nodeConst9.x > nodeConst9.z ) ) {

			nodeVar2 = vec3<f32>( 0.0, 1.0, 0.0 );

		} else {

			nodeVar2 = vec3<f32>( 1.0, 0.0, 0.0 );

		}

		let nodeConst10 = normalize( cross( nodeConst8, nodeVar2 ) );
		let nodeConst11 = cross( nodeConst8, nodeConst10 );
		let nodeConst12 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst13 = ( render.nodeUniform20 - render.nodeUniform21 );
		let nodeConst14 = ( ( render.nodeUniform20 / nodeConst13 ) + render.nodeUniform22 );
		let nodeConst15 = ( - ( ( render.nodeUniform21 * render.nodeUniform20 ) / ( nodeConst13 * length( nodeConst4 ) ) ) );
		nodeVar3 = 0.0;

		for ( var i : i32 = 0; i < 5; i ++ ) {

			let nodeConst16 = fn35( i, 5, nodeConst12 );
			let nodeConst17 = ( nodeConst8 + ( ( ( nodeConst10 * vec3<f32>( nodeConst16.x ) ) + ( nodeConst11 * vec3<f32>( nodeConst16.y ) ) ) * vec3<f32>( nodeConst7 ) ) );
			let nodeConst18 = abs( nodeConst17 );
			let nodeConst19 = max( max( nodeConst18.x, nodeConst18.y ), nodeConst18.z );
			nodeVar4 = textureSampleCompare( nodeUniform23, nodeUniform23_sampler, vec3<f32>( ( - nodeConst17.x ), nodeConst17.yz ), ( nodeConst14 + ( nodeConst15 / nodeConst19 ) ) );
			nodeVar3 = ( nodeVar3 + nodeVar4 );

		}

		nodeVar1 = ( nodeVar3 * 0.2 );
		

	}

	nodeVar5 = mix( 1.0, nodeVar1, render.nodeUniform24 );
	nodeVar6 = ( vec3<f32>( clamp( dot( normalView, nodeConst3 ), 0.0, 1.0 ) ) * ( ( render.nodeUniform13 * vec3<f32>( nodeVar5 ) ) * vec3<f32>( fn54( length( nodeConst2 ), render.nodeUniform25, render.nodeUniform26 ) ) ) );
	let nodeConst20 = clamp( dot( positionViewDirection, normalize( ( nodeConst3 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst21 = exp2( ( ( ( nodeConst20 * -5.55473 ) - 6.98316 ) * nodeConst20 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar6 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst21 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst21 ) ) ) ) ) );
	let nodeConst22 = normalize( ( nodeConst3 + positionViewDirection ) );
	let nodeConst23 = clamp( dot( positionViewDirection, nodeConst22 ), 0.0, 1.0 );
	let nodeConst24 = exp2( ( ( ( nodeConst23 * -5.55473 ) - 6.98316 ) * nodeConst23 ) );
	let nodeConst25 = max( Roughness, 0.045 );
	let nodeConst26 = ( nodeConst25 * nodeConst25 );
	directSpecular = ( directSpecular + ( ( nodeVar6 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst24 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst24 ) ) ) * vec3<f32>( fn120( nodeConst26, clamp( dot( normalView, nodeConst3 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst26, clamp( dot( normalView, nodeConst22 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	lightProbeIrradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	lightProbePriority = ( - 1000000.0 );
	let nodeConst27 = ( ( object.nodeUniform27 - object.nodeUniform28 ) / object.nodeUniform29 );
	let nodeConst28 = ( v_positionWorld + ( ( ( normalWorld * nodeConst27 ) * vec3<f32>( 0.5 ) ) * step( vec3<f32>( 1.5 ), object.nodeUniform29 ) ) );
	let nodeConst29 = ( nodeConst27 * vec3<f32>( 0.01 ) );

	if ( ( ( all( ( nodeConst28 >= ( object.nodeUniform28 - nodeConst29 ) ) ) && all( ( nodeConst28 <= ( object.nodeUniform27 + nodeConst29 ) ) ) ) && ( render.nodeUniform30 >= lightProbePriority ) ) ) {

		let nodeConst30 = ( object.nodeUniform27 - object.nodeUniform28 );
		let nodeConst31 = ( vec3<f32>( 0.5, 0.5, 0.5 ) / object.nodeUniform29 );
		let nodeConst32 = clamp( ( ( ( v_positionWorld + ( ( normalWorld * ( nodeConst30 / object.nodeUniform29 ) ) * vec3<f32>( 0.5 ) ) ) - object.nodeUniform28 ) / nodeConst30 ), nodeConst31, ( vec3<f32>( 1.0 ) - nodeConst31 ) );
		let nodeConst33 = ( ( nodeConst32.z * object.nodeUniform29.z ) + 1.0 );
		let nodeConst34 = ( object.nodeUniform29.z + 2.0 );
		let nodeConst35 = ( nodeConst34 * 7.0 );
		nodeVar7 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, vec3<f32>( nodeConst32.xy, ( ( nodeConst33 + ( nodeConst34 * 0.0 ) ) / nodeConst35 ) ), 0.0 );
		nodeVar8 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, vec3<f32>( nodeConst32.xy, ( ( nodeConst33 + ( nodeConst34 * 1.0 ) ) / nodeConst35 ) ), 0.0 );
		nodeVar9 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, vec3<f32>( nodeConst32.xy, ( ( nodeConst33 + ( nodeConst34 * 2.0 ) ) / nodeConst35 ) ), 0.0 );
		nodeVar10 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, vec3<f32>( nodeConst32.xy, ( ( nodeConst33 + ( nodeConst34 * 3.0 ) ) / nodeConst35 ) ), 0.0 );
		nodeVar11 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, vec3<f32>( nodeConst32.xy, ( ( nodeConst33 + ( nodeConst34 * 4.0 ) ) / nodeConst35 ) ), 0.0 );
		nodeVar12 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, vec3<f32>( nodeConst32.xy, ( ( nodeConst33 + ( nodeConst34 * 5.0 ) ) / nodeConst35 ) ), 0.0 );
		nodeVar13 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, vec3<f32>( nodeConst32.xy, ( ( nodeConst33 + ( nodeConst34 * 6.0 ) ) / nodeConst35 ) ), 0.0 );
		let nodeConst36 = array< vec3<f32>, 9 >( nodeVar7.xyz, vec3<f32>( nodeVar7.w, nodeVar8.xy ), vec3<f32>( nodeVar8.zw, nodeVar9.x ), nodeVar9.yzw, nodeVar10.xyz, vec3<f32>( nodeVar10.w, nodeVar11.xy ), vec3<f32>( nodeVar11.zw, nodeVar12.x ), nodeVar12.yzw, nodeVar13.xyz );
		let nodeConst37 = ( max( ( ( ( ( ( ( ( ( ( nodeConst36[ 0u ] * vec3<f32>( 0.886227 ) ) + ( ( nodeConst36[ 1u ] * vec3<f32>( 1.023328 ) ) * vec3<f32>( normalWorld.y ) ) ) + ( ( nodeConst36[ 2u ] * vec3<f32>( 1.023328 ) ) * vec3<f32>( normalWorld.z ) ) ) + ( ( nodeConst36[ 3u ] * vec3<f32>( 1.023328 ) ) * vec3<f32>( normalWorld.x ) ) ) + ( ( ( nodeConst36[ 4u ] * vec3<f32>( 0.858086 ) ) * vec3<f32>( normalWorld.x ) ) * vec3<f32>( normalWorld.y ) ) ) + ( ( ( nodeConst36[ 5u ] * vec3<f32>( 0.858086 ) ) * vec3<f32>( normalWorld.y ) ) * vec3<f32>( normalWorld.z ) ) ) + ( nodeConst36[ 6u ] * vec3<f32>( ( ( ( normalWorld.z * normalWorld.z ) * 0.743125 ) - 0.247708 ) ) ) ) + ( ( ( nodeConst36[ 7u ] * vec3<f32>( 0.858086 ) ) * vec3<f32>( normalWorld.x ) ) * vec3<f32>( normalWorld.z ) ) ) + ( ( nodeConst36[ 8u ] * vec3<f32>( 0.429043 ) ) * vec3<f32>( ( ( normalWorld.x * normalWorld.x ) - ( normalWorld.y * normalWorld.y ) ) ) ) ), vec3<f32>( 0.0, 0.0, 0.0 ) ) * vec3<f32>( render.nodeUniform32 ) );
		lightProbeIrradiance = nodeConst37;
		lightProbePriority = render.nodeUniform30;
		

	}

	irradiance = ( irradiance + lightProbeIrradiance );
	nodeVar14 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar14 );
	nodeVar15 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar15 );
	let nodeConst38 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst38 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst38 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst38 ) ), vec3<f32>( nodeConst38 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
