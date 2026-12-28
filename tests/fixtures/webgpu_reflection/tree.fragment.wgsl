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
@binding( 1 ) @group( 1 ) var nodeUniform14_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform14 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform23_sampler : sampler_comparison;
@binding( 4 ) @group( 1 ) var nodeUniform23 : texture_depth_2d;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform11 : mat3x3<f32>,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform15 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform5 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform29 : vec3<f32>,
	nodeUniform17 : vec3<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform20 : mat4x4<f32>,
	nodeUniform21 : f32,
	nodeUniform22 : f32,
	nodeUniform24 : f32,
	nodeUniform25 : vec2<f32>,
	nodeUniform26 : f32,
	nodeUniform30 : vec3<f32>,
	nodeUniform31 : f32,
	nodeUniform32 : f32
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
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> Output : vec4<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> nodeVar6 : f32;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> nodeVar14 : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> nodeVar15 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> nodeVar16 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> nodeVar17 : vec4<f32>;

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
	@location( 4 ) nodeVarying6 : vec2<f32>,
	@location( 5 ) nodeVarying7 : vec3<f32>,
	@location( 6 ) nodeVarying8 : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst3 = ( nodeVarying6 - vec2<f32>( 0.5, 0.5 ) );
	DiffuseColor = vec4<f32>( ( vec3<f32>( ( ( clamp( ( max( abs( nodeConst3.x ), abs( nodeConst3.y ) ) / 0.5 ), 0.85, 1.0 ) - 0.5 ) * 2.0 ) ) - nodeVarying7 ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform7 );
	DiffuseColor.w = 1.0;
	Metalness = object.nodeUniform8;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst4 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( object.nodeUniform9, 0.045 ) + max( max( nodeConst4.x, nodeConst4.y ), nodeConst4.z ) ), 1.0 );
	SpecularColor = vec3<f32>( 0.04, 0.04, 0.04 );
	SpecularColorBlended = mix( vec3<f32>( 0.04, 0.04, 0.04 ), DiffuseColor.xyz, Metalness );
	SpecularF90 = 1.0;
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform8 ) ) );
	let nodeConst5 = abs( ( nodeVarying8.y - object.nodeUniform12 ) );
	let nodeConst6 = abs( ( nodeVarying8.y - object.nodeUniform13 ) );

	if ( ( nodeConst5 <= 0.15 ) ) {

		nodeVar3 = ( ( 0.15 - nodeConst5 ) * ( ( 1.7 - nodeVarying8.y ) * 10.0 ) );

	} else {

		nodeVar3 = 0.0;

	}


	if ( ( nodeConst6 <= 0.15 ) ) {

		nodeVar4 = ( ( 0.15 - nodeConst6 ) * ( ( 1.7 - nodeVarying8.y ) * 10.0 ) );

	} else {

		nodeVar4 = nodeVar3;

	}

	let nodeConst7 = vec3<f32>( nodeVar3, 0.0, nodeVar4 );
	EmissiveColor = ( ( nodeConst7 * nodeConst7 ) * nodeVarying7 );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst8 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar5 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeConst8, 0.0 ).xy;
	let dfg = nodeVar5;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst9 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform17 - render.nodeUniform18 ), 0.0 ) ).xyz );
	shadowPositionWorld = v_positionWorld;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst10 = ( render.nodeUniform20 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform21 ) ) ), 1.0 ) );
	let nodeConst11 = ( nodeConst10.xyz / vec3<f32>( nodeConst10.w ) );
	let nodeConst12 = vec3<f32>( nodeConst11.x, ( 1.0 - nodeConst11.y ), ( nodeConst11.z + render.nodeUniform22 ) );

	if ( ( ( ( ( ( nodeConst12.x >= 0.0 ) && ( nodeConst12.x <= 1.0 ) ) && ( nodeConst12.y >= 0.0 ) ) && ( nodeConst12.y <= 1.0 ) ) && ( nodeConst12.z <= 1.0 ) ) ) {

		let nodeConst13 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst14 = ( vec2<f32>( render.nodeUniform24 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform25 ) );
		let nodeConst15 = ( nodeConst12.xy + ( fn35( 0, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar7 = textureSampleCompare( nodeUniform23, nodeUniform23_sampler, nodeConst15, nodeConst12.z );
		let nodeConst16 = ( nodeConst12.xy + ( fn35( 1, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar8 = textureSampleCompare( nodeUniform23, nodeUniform23_sampler, nodeConst16, nodeConst12.z );
		let nodeConst17 = ( nodeConst12.xy + ( fn35( 2, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar9 = textureSampleCompare( nodeUniform23, nodeUniform23_sampler, nodeConst17, nodeConst12.z );
		let nodeConst18 = ( nodeConst12.xy + ( fn35( 3, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar10 = textureSampleCompare( nodeUniform23, nodeUniform23_sampler, nodeConst18, nodeConst12.z );
		let nodeConst19 = ( nodeConst12.xy + ( fn35( 4, 5, nodeConst13 ) * nodeConst14 ) );
		nodeVar11 = textureSampleCompare( nodeUniform23, nodeUniform23_sampler, nodeConst19, nodeConst12.z );
		nodeVar6 = ( ( ( ( ( nodeVar7 + nodeVar8 ) + nodeVar9 ) + nodeVar10 ) + nodeVar11 ) * 0.2 );

	} else {

		nodeVar6 = 1.0;

	}

	nodeVar12 = mix( 1.0, nodeVar6, render.nodeUniform26 );
	nodeVar13 = ( vec3<f32>( clamp( dot( normalView, nodeConst9 ), 0.0, 1.0 ) ) * ( render.nodeUniform19 * vec3<f32>( nodeVar12 ) ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst20 = clamp( dot( positionViewDirection, normalize( ( nodeConst9 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst21 = exp2( ( ( ( nodeConst20 * -5.55473 ) - 6.98316 ) * nodeConst20 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar13 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst21 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst21 ) ) ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst22 = normalize( ( nodeConst9 + positionViewDirection ) );
	let nodeConst23 = clamp( dot( positionViewDirection, nodeConst22 ), 0.0, 1.0 );
	let nodeConst24 = exp2( ( ( ( nodeConst23 * -5.55473 ) - 6.98316 ) * nodeConst23 ) );
	let nodeConst25 = max( Roughness, 0.045 );
	let nodeConst26 = ( nodeConst25 * nodeConst25 );
	directSpecular = ( directSpecular + ( ( nodeVar13 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst24 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst24 ) ) ) * vec3<f32>( fn120( nodeConst26, clamp( dot( normalView, nodeConst9 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst26, clamp( dot( normalView, nodeConst22 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	let nodeConst27 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform27 - render.nodeUniform28 ), 0.0 ) ).xyz );
	nodeVar14 = ( vec3<f32>( clamp( dot( normalView, nodeConst27 ), 0.0, 1.0 ) ) * render.nodeUniform29 );
	let nodeConst28 = clamp( dot( positionViewDirection, normalize( ( nodeConst27 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst29 = exp2( ( ( ( nodeConst28 * -5.55473 ) - 6.98316 ) * nodeConst28 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar14 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst29 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst29 ) ) ) ) ) );
	let nodeConst30 = normalize( ( nodeConst27 + positionViewDirection ) );
	let nodeConst31 = clamp( dot( positionViewDirection, nodeConst30 ), 0.0, 1.0 );
	let nodeConst32 = exp2( ( ( ( nodeConst31 * -5.55473 ) - 6.98316 ) * nodeConst31 ) );
	let nodeConst33 = max( Roughness, 0.045 );
	let nodeConst34 = ( nodeConst33 * nodeConst33 );
	directSpecular = ( directSpecular + ( ( nodeVar14 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst32 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst32 ) ) ) * vec3<f32>( fn120( nodeConst34, clamp( dot( normalView, nodeConst27 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst34, clamp( dot( normalView, nodeConst30 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	nodeVar15 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar15 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar16 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar16 );
	let nodeConst35 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst35 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst35 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst35 ) ), vec3<f32>( nodeConst35 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	Output = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	nodeVar17 = vec4<f32>( mix( Output.xyz, render.nodeUniform30, smoothstep( render.nodeUniform31, render.nodeUniform32, ( - v_positionView.z ) ) ), Output.w );
	let nodeConst36 = nodeVar17;
	Output = nodeConst36;

	// result

	output.color = nodeConst36;

	return output;

}
