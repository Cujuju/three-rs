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
@binding( 0 ) @group( 1 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform0 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform11_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform11 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform18_sampler : sampler_comparison;
@binding( 6 ) @group( 1 ) var nodeUniform18 : texture_depth_2d;

struct renderStruct {
	nodeUniform2 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform23 : vec3<f32>,
	nodeUniform24 : vec3<f32>,
	nodeUniform22 : vec3<f32>,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : vec3<f32>,
	cameraWorldMatrix : mat4x4<f32>,
	nodeUniform29 : vec3<f32>,
	nodeUniform30 : f32,
	nodeUniform31 : f32,
	nodeUniform15 : mat4x4<f32>,
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform19 : f32,
	nodeUniform20 : vec2<f32>,
	nodeUniform21 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform4 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> normalLocal : vec3<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> Metalness : f32;
var<private> Roughness : f32;
var<private> SpecularColor : vec3<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> nodeVar12 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> nodeVar13 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> nodeVar14 : vec4<f32>;

// codes
fn fn144 ( p : vec3<f32> ) -> vec3<f32> {

	


	return fract( ( sin( vec3<f32>( dot( p, vec3<f32>( 127.1, 311.7, 74.7 ) ), dot( p, vec3<f32>( 269.5, 183.3, 246.1 ) ), dot( p, vec3<f32>( 113.5, 271.9, 124.6 ) ) ) ) * vec3<f32>( 18.5453 ) ) );

}


fn fn145 ( p : vec3<f32>, time : f32 ) -> f32 {

	var nodeVar0 : f32;

	let nodeConst0 = floor( p );
	let nodeConst1 = fract( p );
	nodeVar0 = 8.0;

	for ( var x : i32 = -1; x <= 1; x ++ ) {


		for ( var y : i32 = -1; y <= 1; y ++ ) {


			for ( var z : i32 = -1; z <= 1; z ++ ) {

				let nodeConst2 = vec3<f32>( f32( x ), f32( y ), f32( z ) );
				let nodeConst3 = fn144( ( nodeConst0 + nodeConst2 ) );
				let nodeConst4 = ( ( nodeConst2 - nodeConst1 ) + ( ( sin( ( vec3<f32>( time ) + ( nodeConst3 * vec3<f32>( 6.283185307179586 ) ) ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) ) );
				nodeVar0 = min( nodeVar0, dot( nodeConst4, nodeConst4 ) );

			}


		}


	}


	return nodeVar0;

}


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
	@location( 1 ) positionLocal : vec3<f32>,
	@location( 2 ) v_normalViewGeometry : vec3<f32>,
	@location( 3 ) v_positionViewDirection : vec3<f32>,
	@location( 4 ) v_positionWorld : vec3<f32>,
	@location( 5 ) nodeVarying6 : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, ( positionLocal.yz * vec2<f32>( 1.0 ) ) );
	normalLocal = nodeVarying6;
	let nodeConst0 = normalize( abs( normalLocal ) );
	let nodeConst1 = ( nodeConst0 / vec3<f32>( dot( nodeConst0, vec3<f32>( 1.0, 1.0, 1.0 ) ) ) );
	nodeVar1 = textureSample( nodeUniform0, nodeUniform0_sampler, ( positionLocal.zx * vec2<f32>( 1.0 ) ) );
	nodeVar2 = textureSample( nodeUniform0, nodeUniform0_sampler, ( positionLocal.xy * vec2<f32>( 1.0 ) ) );
	let nodeConst2 = ( ( ( ( ( nodeVar0 * vec4<f32>( nodeConst1.x ) ) + ( nodeVar1 * vec4<f32>( nodeConst1.y ) ) ) + ( nodeVar2 * vec4<f32>( nodeConst1.z ) ) ) + vec4<f32>( vec3<f32>( 0.0, 0.13286832154414627, 1.0 ), 1.0 ) ) * vec4<f32>( 0.8 ) );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	DiffuseColor = mix( nodeConst2, ( nodeConst2 + vec4<f32>( fn145( ( v_positionWorld * vec3<f32>( 6.0 ) ), ( render.nodeUniform2 * 0.8 ) ) ) ), mix( clamp( ( 1.0 - distance( v_positionWorld.y, 0.0 ) ), 0.0, 1.0 ), 0.0, normalWorld.y ) );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform6 );
	DiffuseColor.w = 1.0;
	Metalness = object.nodeUniform7;
	let nodeConst3 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( object.nodeUniform8, 0.045 ) + max( max( nodeConst3.x, nodeConst3.y ), nodeConst3.z ) ), 1.0 );
	SpecularColor = vec3<f32>( 0.04, 0.04, 0.04 );
	SpecularColorBlended = mix( vec3<f32>( 0.04, 0.04, 0.04 ), DiffuseColor.xyz, Metalness );
	SpecularF90 = 1.0;
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform7 ) ) );
	EmissiveColor = ( object.nodeUniform9 * vec3<f32>( object.nodeUniform10 ) );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst4 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar3 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, nodeConst4, 0.0 ).xy;
	let dfg = nodeVar3;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst5 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform12 - render.nodeUniform13 ), 0.0 ) ).xyz );
	shadowPositionWorld = v_positionWorld;
	let nodeConst6 = ( render.nodeUniform15 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform16 ) ) ), 1.0 ) );
	let nodeConst7 = ( nodeConst6.xyz / vec3<f32>( nodeConst6.w ) );
	let nodeConst8 = vec3<f32>( nodeConst7.x, ( 1.0 - nodeConst7.y ), ( nodeConst7.z + render.nodeUniform17 ) );

	if ( ( ( ( ( ( nodeConst8.x >= 0.0 ) && ( nodeConst8.x <= 1.0 ) ) && ( nodeConst8.y >= 0.0 ) ) && ( nodeConst8.y <= 1.0 ) ) && ( nodeConst8.z <= 1.0 ) ) ) {

		let nodeConst9 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst10 = ( vec2<f32>( render.nodeUniform19 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform20 ) );
		let nodeConst11 = ( nodeConst8.xy + ( fn35( 0, 5, nodeConst9 ) * nodeConst10 ) );
		nodeVar5 = textureSampleCompare( nodeUniform18, nodeUniform18_sampler, nodeConst11, nodeConst8.z );
		let nodeConst12 = ( nodeConst8.xy + ( fn35( 1, 5, nodeConst9 ) * nodeConst10 ) );
		nodeVar6 = textureSampleCompare( nodeUniform18, nodeUniform18_sampler, nodeConst12, nodeConst8.z );
		let nodeConst13 = ( nodeConst8.xy + ( fn35( 2, 5, nodeConst9 ) * nodeConst10 ) );
		nodeVar7 = textureSampleCompare( nodeUniform18, nodeUniform18_sampler, nodeConst13, nodeConst8.z );
		let nodeConst14 = ( nodeConst8.xy + ( fn35( 3, 5, nodeConst9 ) * nodeConst10 ) );
		nodeVar8 = textureSampleCompare( nodeUniform18, nodeUniform18_sampler, nodeConst14, nodeConst8.z );
		let nodeConst15 = ( nodeConst8.xy + ( fn35( 4, 5, nodeConst9 ) * nodeConst10 ) );
		nodeVar9 = textureSampleCompare( nodeUniform18, nodeUniform18_sampler, nodeConst15, nodeConst8.z );
		nodeVar4 = ( ( ( ( ( nodeVar5 + nodeVar6 ) + nodeVar7 ) + nodeVar8 ) + nodeVar9 ) * 0.2 );

	} else {

		nodeVar4 = 1.0;

	}

	nodeVar10 = mix( 1.0, nodeVar4, render.nodeUniform21 );
	nodeVar11 = ( vec3<f32>( clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 ) ) * ( render.nodeUniform14 * vec3<f32>( nodeVar10 ) ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst16 = clamp( dot( positionViewDirection, normalize( ( nodeConst5 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst17 = exp2( ( ( ( nodeConst16 * -5.55473 ) - 6.98316 ) * nodeConst16 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar11 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst17 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst17 ) ) ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst18 = normalize( ( nodeConst5 + positionViewDirection ) );
	let nodeConst19 = clamp( dot( positionViewDirection, nodeConst18 ), 0.0, 1.0 );
	let nodeConst20 = exp2( ( ( ( nodeConst19 * -5.55473 ) - 6.98316 ) * nodeConst19 ) );
	let nodeConst21 = max( Roughness, 0.045 );
	let nodeConst22 = ( nodeConst21 * nodeConst21 );
	directSpecular = ( directSpecular + ( ( nodeVar11 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst20 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst20 ) ) ) * vec3<f32>( fn120( nodeConst22, clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst22, clamp( dot( normalView, nodeConst18 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst23 = normalize( render.nodeUniform24 );
	irradiance = ( irradiance + mix( render.nodeUniform22, render.nodeUniform23, ( ( dot( normalWorld, nodeConst23 ) * 0.5 ) + 0.5 ) ) );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst24 = dot( normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), normalView ), normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) ), 0.0 ) ).xyz ), nodeConst23 );
	let nodeConst25 = ( length( vec2<f32>( dpdx( nodeConst24 ), - dpdy( nodeConst24 ) ) ) * 0.5 );
	let nodeConst26 = ( nodeConst24 + nodeConst25 );
	let nodeConst27 = ( Roughness * Roughness );
	let nodeConst28 = ( ( nodeConst27 * 2.0 ) / ( nodeConst27 + 1.0 ) );
	let nodeConst29 = ( ( nodeConst28 * nodeConst28 ) * ( 1.0 - ( nodeConst24 * nodeConst24 ) ) );
	let nodeConst30 = ( nodeConst24 - nodeConst25 );
	radiance = ( radiance + ( mix( render.nodeUniform22, render.nodeUniform23, clamp( ( ( nodeConst24 / max( ( sqrt( ( ( nodeConst26 * nodeConst26 ) + nodeConst29 ) ) + sqrt( ( ( nodeConst30 * nodeConst30 ) + nodeConst29 ) ) ), 0.0002 ) ) + 0.5 ), 0.0, 1.0 ) ) / vec3<f32>( 3.141592653589793 ) ) );
	let nodeConst31 = normalize( render.nodeUniform28 );
	irradiance = ( irradiance + mix( render.nodeUniform26, render.nodeUniform27, ( ( dot( normalWorld, nodeConst31 ) * 0.5 ) + 0.5 ) ) );
	let nodeConst32 = dot( normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), normalView ), normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) ), 0.0 ) ).xyz ), nodeConst31 );
	let nodeConst33 = ( length( vec2<f32>( dpdx( nodeConst32 ), - dpdy( nodeConst32 ) ) ) * 0.5 );
	let nodeConst34 = ( nodeConst32 + nodeConst33 );
	let nodeConst35 = ( Roughness * Roughness );
	let nodeConst36 = ( ( nodeConst35 * 2.0 ) / ( nodeConst35 + 1.0 ) );
	let nodeConst37 = ( ( nodeConst36 * nodeConst36 ) * ( 1.0 - ( nodeConst32 * nodeConst32 ) ) );
	let nodeConst38 = ( nodeConst32 - nodeConst33 );
	radiance = ( radiance + ( mix( render.nodeUniform26, render.nodeUniform27, clamp( ( ( nodeConst32 / max( ( sqrt( ( ( nodeConst34 * nodeConst34 ) + nodeConst37 ) ) + sqrt( ( ( nodeConst38 * nodeConst38 ) + nodeConst37 ) ) ), 0.0002 ) ) + 0.5 ), 0.0, 1.0 ) ) / vec3<f32>( 3.141592653589793 ) ) );
	ambientOcclusion = 1.0;
	nodeVar12 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar12 );
	nodeVar13 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar13 );
	let nodeConst39 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst39 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst39 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst39 ) ), vec3<f32>( nodeConst39 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	Output = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	nodeVar14 = vec4<f32>( mix( Output.xyz, render.nodeUniform29, smoothstep( render.nodeUniform30, render.nodeUniform31, ( - v_positionView.z ) ) ), Output.w );
	let nodeConst40 = nodeVar14;
	Output = nodeConst40;

	// result

	output.color = nodeConst40;

	return output;

}
