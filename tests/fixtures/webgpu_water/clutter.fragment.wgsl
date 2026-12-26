// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : vec4<f32>,
	
};
var<private> output : OutputType;

// uniforms
@binding( 1 ) @group( 1 ) var nodeUniform1_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform1 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform4_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform8_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform8 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform11_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform11 : texture_2d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform19_sampler : sampler;
@binding( 10 ) @group( 1 ) var nodeUniform19 : texture_2d<f32>;
@binding( 11 ) @group( 1 ) var nodeUniform26_sampler : sampler;
@binding( 12 ) @group( 1 ) var nodeUniform26 : texture_2d<f32>;
@binding( 13 ) @group( 1 ) var nodeUniform31_sampler : sampler;
@binding( 14 ) @group( 1 ) var nodeUniform31 : texture_2d<f32>;
@binding( 15 ) @group( 1 ) var nodeUniform36_sampler : sampler;
@binding( 16 ) @group( 1 ) var nodeUniform36 : texture_2d<f32>;
@binding( 17 ) @group( 1 ) var nodeUniform38_sampler : sampler;
@binding( 18 ) @group( 1 ) var nodeUniform38 : texture_2d<f32>;
@binding( 19 ) @group( 1 ) var nodeUniform39_sampler : sampler;
@binding( 20 ) @group( 1 ) var nodeUniform39 : texture_cube<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform2 : mat3x3<f32>,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform9 : mat3x3<f32>,
	nodeUniform10 : f32,
	nodeUniform12 : mat3x3<f32>,
	nodeUniform14 : mat3x3<f32>,
	nodeUniform15 : f32,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform20 : mat3x3<f32>,
	nodeUniform21 : f32,
	nodeUniform22 : f32,
	nodeUniform23 : vec3<f32>,
	nodeUniform24 : vec3<f32>,
	nodeUniform25 : f32,
	nodeUniform27 : mat3x3<f32>,
	nodeUniform30 : mat4x4<f32>,
	nodeUniform32 : mat3x3<f32>,
	nodeUniform33 : vec2<f32>,
	nodeUniform35 : mat4x4<f32>,
	nodeUniform40 : mat4x4<f32>,
	nodeUniform42 : f32,
	nodeUniform43 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform37 : vec2<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraWorldMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> AmbientOcclusion : f32;
var<private> nodeVar1 : vec4<f32>;
var<private> Metalness : f32;
var<private> nodeVar2 : vec4<f32>;
var<private> Roughness : f32;
var<private> nodeVar3 : vec4<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> IOR : f32;
var<private> SpecularColor : vec3<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> Transmission : f32;
var<private> nodeVar4 : vec4<f32>;
var<private> Thickness : f32;
var<private> AttenuationDistance : f32;
var<private> AttenuationColor : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> Output : vec4<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> nodeVar6 : f32;
var<private> tangentViewFrame : vec3<f32>;
var<private> NORMAL_tangentView : vec3<f32>;
var<private> bitangentViewFrame : vec3<f32>;
var<private> NORMAL_bitangentView : vec3<f32>;
var<private> NORMAL_TBNViewMatrix : mat3x3<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar18 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> irradiance : vec3<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> ambientOcclusion : f32;
var<private> nodeVar21 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> nodeVar22 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn135 ( n : vec3<f32>, v : vec3<f32>, thickness : f32, ior : f32, modelMatrix : mat4x4<f32> ) -> vec3<f32> {

	


	return ( normalize( refract( ( - v ), normalize( n ), ( 1.0 / ior ) ) ) * ( vec3<f32>( thickness ) * vec3<f32>( length( modelMatrix[ 0u ].xyz ), length( modelMatrix[ 1u ].xyz ), length( modelMatrix[ 2u ].xyz ) ) ) );

}


fn fn137 ( transmissionDistance : f32, attenuationColor : vec3<f32>, attenuationDistance : f32 ) -> vec3<f32> {

	


	if ( ( attenuationDistance != 0.0 ) ) {

		return exp( ( ( - ( ( - log( attenuationColor ) ) / vec3<f32>( attenuationDistance ) ) ) * vec3<f32>( transmissionDistance ) ) );

	}


	return vec3<f32>( 1.0, 1.0, 1.0 );

}


fn fn136 ( roughness : f32, ior : f32 ) -> f32 {

	


	return ( roughness * clamp( ( ( ior * 2.0 ) - 2.0 ), 0.0, 1.0 ) );

}


fn fn126 ( specularColor : vec3<f32>, specularF90 : f32, dfg : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( ( specularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( specularF90 * dfg.y ) ) );
	let nodeConst1 = ( specularColor + ( ( vec3<f32>( 1.0 ) - specularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst2 = ( 1.0 - ( dfg.x + dfg.y ) );

	return ( nodeConst0 + ( ( ( nodeConst0 * nodeConst1 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst2 ) * nodeConst1 ) ) ) * vec3<f32>( nodeConst2 ) ) );

}




@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@location( 3 ) v_positionViewDirection : vec3<f32>,
	@location( 4 ) nodeVarying6 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform1, nodeUniform1_sampler, ( object.nodeUniform2 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	DiffuseColor = ( vec4<f32>( object.nodeUniform0, 1.0 ) * nodeVar0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform3 );
	DiffuseColor.w = 1.0;
	nodeVar1 = textureSample( nodeUniform4, nodeUniform4_sampler, ( object.nodeUniform5 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	AmbientOcclusion = ( ( ( nodeVar1.x - 1.0 ) * object.nodeUniform6 ) + 1.0 );
	nodeVar2 = textureSample( nodeUniform8, nodeUniform8_sampler, ( object.nodeUniform9 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	Metalness = ( object.nodeUniform7 * nodeVar2.z );
	nodeVar3 = textureSample( nodeUniform11, nodeUniform11_sampler, ( object.nodeUniform12 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst0 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( ( object.nodeUniform10 * nodeVar3.y ), 0.045 ) + max( max( nodeConst0.x, nodeConst0.y ), nodeConst0.z ) ), 1.0 );
	IOR = object.nodeUniform15;
	let nodeConst1 = ( ( IOR - 1.0 ) / ( IOR + 1.0 ) );
	SpecularColor = ( min( ( vec3<f32>( ( nodeConst1 * nodeConst1 ) ) * object.nodeUniform16 ), vec3<f32>( 1.0, 1.0, 1.0 ) ) * vec3<f32>( object.nodeUniform17 ) );
	SpecularColorBlended = mix( SpecularColor, DiffuseColor.xyz, Metalness );
	SpecularF90 = mix( object.nodeUniform17, 1.0, Metalness );
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - ( object.nodeUniform7 * nodeVar2.z ) ) ) );
	nodeVar4 = textureSample( nodeUniform19, nodeUniform19_sampler, ( object.nodeUniform20 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	Transmission = ( object.nodeUniform18 * nodeVar4.x );
	Thickness = object.nodeUniform21;
	AttenuationDistance = object.nodeUniform22;
	AttenuationColor = object.nodeUniform23;
	nodeVar5 = textureSample( nodeUniform26, nodeUniform26_sampler, ( object.nodeUniform27 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	EmissiveColor = ( vec4<f32>( ( object.nodeUniform24 * vec3<f32>( object.nodeUniform25 ) ), 1.0 ) * nodeVar5 ).xyz;
	NORMAL_normalView = normalViewGeometry;
	let nodeConst2 = cross( - dpdy( v_positionView ), NORMAL_normalView );
	let nodeConst3 = dpdx( nodeVarying6 );
	let nodeConst4 = cross( NORMAL_normalView, dpdx( v_positionView ) );
	let nodeConst5 = - dpdy( nodeVarying6 );
	let nodeConst6 = ( ( nodeConst2 * vec3<f32>( nodeConst3.x ) ) + ( nodeConst4 * vec3<f32>( nodeConst5.x ) ) );
	let nodeConst7 = ( ( nodeConst2 * vec3<f32>( nodeConst3.y ) ) + ( nodeConst4 * vec3<f32>( nodeConst5.y ) ) );
	let nodeConst8 = max( dot( nodeConst6, nodeConst6 ), dot( nodeConst7, nodeConst7 ) );

	if ( ( nodeConst8 == 0.0 ) ) {

		nodeVar6 = 0.0;

	} else {

		nodeVar6 = inverseSqrt( nodeConst8 );

	}

	tangentViewFrame = ( nodeConst6 * vec3<f32>( nodeVar6 ) );
	NORMAL_tangentView = tangentViewFrame;
	bitangentViewFrame = ( nodeConst7 * vec3<f32>( nodeVar6 ) );
	NORMAL_bitangentView = bitangentViewFrame;
	NORMAL_TBNViewMatrix = mat3x3<f32>( NORMAL_tangentView, NORMAL_bitangentView, NORMAL_normalView );
	nodeVar7 = textureSample( nodeUniform31, nodeUniform31_sampler, ( object.nodeUniform32 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	let nodeConst9 = ( ( nodeVar7 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) );
	normalView = normalize( ( NORMAL_TBNViewMatrix * vec3<f32>( ( nodeConst9.xy * object.nodeUniform33 ), nodeConst9.z ) ) );
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst10 = normalize( ( render.cameraPosition - v_positionWorld ) );
	let nodeConst11 = fn135( normalWorld, nodeConst10, Thickness, IOR, object.nodeUniform35 );
	let nodeConst12 = ( render.cameraProjectionMatrix * ( render.cameraViewMatrix * vec4<f32>( ( v_positionWorld + nodeConst11 ), 1.0 ) ) );
	nodeVar8 = ( nodeConst12.xy / vec2<f32>( nodeConst12.w ) );
	nodeVar8 = ( nodeVar8 + vec2<f32>( 1.0 ) );
	nodeVar8 = ( nodeVar8 / vec2<f32>( 2.0 ) );
	nodeVar8 = vec2<f32>( nodeVar8.x, ( 1.0 - nodeVar8.y ) );
	let nodeConst13 = vec2<f32>( Roughness, clamp( dot( normalWorld, nodeConst10 ), 0.0, 1.0 ) );
	nodeVar9 = textureSampleLevel( nodeUniform36, nodeUniform36_sampler, nodeConst13, 0.0 ).xy;
	let nodeConst14 = ( DiffuseContribution * fn137( length( nodeConst11 ), AttenuationColor, AttenuationDistance ) );
	let cameraViewport = vec4<f32>( 0.0, 0.0, render.nodeUniform37.x, render.nodeUniform37.y );
	let nodeConst15 = ( ( ( nodeVar8 * cameraViewport.zw ) + cameraViewport.xy ) / render.nodeUniform37 );
	let nodeConst16 = ( log2( cameraViewport.z ) * fn136( Roughness, IOR ) );
	let nodeConst17 = vec4<f32>( vec2<f32>( textureDimensions( nodeUniform38, i32( nodeConst16 ) ) ), vec2<f32>( textureDimensions( nodeUniform38, i32( ( nodeConst16 + 1.0 ) ) ) ) );
	let nodeConst18 = ( ( vec4<f32>( vec3<f32>( nodeConst15, 0.0 ), 1.0 ).xyxy * nodeConst17 ) + vec4<f32>( 0.5 ) );
	let nodeConst19 = fract( nodeConst18 );
	let nodeConst20 = ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst19 * ( nodeConst19 * ( ( vec4<f32>( 3.0 ) * nodeConst19 ) - vec4<f32>( 6.0 ) ) ) ) + vec4<f32>( 4.0 ) ) );
	let nodeConst21 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst19 * ( ( nodeConst19 * ( ( - nodeConst19 ) + vec4<f32>( 3.0 ) ) ) - vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst20 );
	let nodeConst22 = floor( nodeConst18 );
	let nodeConst23 = ( vec4<f32>( 1.0 ) / nodeConst17 );
	let nodeConst24 = ( ( ( nodeConst22 + ( vec4<f32>( -1.0 ) + ( nodeConst20 / nodeConst21 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst23 );
	let nodeConst25 = floor( nodeConst16 );
	nodeVar10 = textureSampleLevel( nodeUniform38, nodeUniform38_sampler, nodeConst24.xy, nodeConst25 );
	let nodeConst26 = ( vec4<f32>( 0.16666666666666666 ) * pow( nodeConst19, vec4<f32>( 3.0 ) ) );
	let nodeConst27 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst19 * ( ( nodeConst19 * ( ( vec4<f32>( -3.0 ) * nodeConst19 ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst26 );
	let nodeConst28 = ( ( ( nodeConst22 + ( vec4<f32>( 1.0 ) + ( nodeConst26 / nodeConst27 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst23 );
	nodeVar11 = textureSampleLevel( nodeUniform38, nodeUniform38_sampler, vec2<f32>( nodeConst28.xy.x, nodeConst24.xy.y ), nodeConst25 );
	nodeVar12 = textureSampleLevel( nodeUniform38, nodeUniform38_sampler, vec2<f32>( nodeConst24.xy.x, nodeConst28.xy.y ), nodeConst25 );
	nodeVar13 = textureSampleLevel( nodeUniform38, nodeUniform38_sampler, nodeConst28.xy, nodeConst25 );
	let nodeConst29 = ceil( nodeConst16 );
	nodeVar14 = textureSampleLevel( nodeUniform38, nodeUniform38_sampler, nodeConst24.zw, nodeConst29 );
	nodeVar15 = textureSampleLevel( nodeUniform38, nodeUniform38_sampler, vec2<f32>( nodeConst28.zw.x, nodeConst24.zw.y ), nodeConst29 );
	nodeVar16 = textureSampleLevel( nodeUniform38, nodeUniform38_sampler, vec2<f32>( nodeConst24.zw.x, nodeConst28.zw.y ), nodeConst29 );
	nodeVar17 = textureSampleLevel( nodeUniform38, nodeUniform38_sampler, nodeConst28.zw, nodeConst29 );
	let nodeConst30 = mix( ( ( vec4<f32>( nodeConst21.xy.y ) * ( ( vec4<f32>( nodeConst21.xy.x ) * nodeVar10 ) + ( vec4<f32>( nodeConst27.xy.x ) * nodeVar11 ) ) ) + ( vec4<f32>( nodeConst27.xy.y ) * ( ( vec4<f32>( nodeConst21.xy.x ) * nodeVar12 ) + ( vec4<f32>( nodeConst27.xy.x ) * nodeVar13 ) ) ) ), ( ( vec4<f32>( nodeConst21.zw.y ) * ( ( vec4<f32>( nodeConst21.zw.x ) * nodeVar14 ) + ( vec4<f32>( nodeConst27.zw.x ) * nodeVar15 ) ) ) + ( vec4<f32>( nodeConst27.zw.y ) * ( ( vec4<f32>( nodeConst21.zw.x ) * nodeVar16 ) + ( vec4<f32>( nodeConst27.zw.x ) * nodeVar17 ) ) ) ), fract( nodeConst16 ) );
	let nodeConst31 = vec4<f32>( ( ( vec3<f32>( 1.0 ) - ( ( SpecularColorBlended * vec3<f32>( nodeVar9.x ) ) + vec3<f32>( ( SpecularF90 * nodeVar9.y ) ) ) ) * ( nodeConst14 * nodeConst30.xyz ) ), ( 1.0 - ( ( 1.0 - nodeConst30.w ) * ( ( ( nodeConst14.x + nodeConst14.y ) + nodeConst14.z ) / 3.0 ) ) ) );
	DiffuseColor.w = ( DiffuseColor.w * mix( 1.0, nodeConst31.w, Transmission ) );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst32 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar18 = textureSampleLevel( nodeUniform36, nodeUniform36_sampler, nodeConst32, 0.0 ).xy;
	let dfg = nodeVar18;
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst33 = normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), normalView ), normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) ), 0.0 ) ).xyz );
	let nodeConst34 = ( object.nodeUniform40 * vec4<f32>( nodeConst33, 1.0 ) );
	let nodeConst35 = clamp( Roughness, 0.0, 1.0 );
	nodeVar19 = textureSampleLevel( nodeUniform39, nodeUniform39_sampler, vec3<f32>( ( - nodeConst34.x ), nodeConst34.yz ), ( ( object.nodeUniform42 * nodeConst35 ) * ( 2.0 - nodeConst35 ) ) );
	radiance = ( radiance + ( nodeVar19.xyz * vec3<f32>( object.nodeUniform43 ) ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst36 = ( object.nodeUniform40 * vec4<f32>( normalWorld, 1.0 ) );
	let nodeConst37 = clamp( 1.0, 0.0, 1.0 );
	nodeVar20 = textureSampleLevel( nodeUniform39, nodeUniform39_sampler, vec3<f32>( ( - nodeConst36.x ), nodeConst36.yz ), ( ( object.nodeUniform42 * nodeConst37 ) * ( 2.0 - nodeConst37 ) ) );
	irradiance = ( irradiance + ( ( nodeVar20.xyz * vec3<f32>( 3.141592653589793 ) ) * vec3<f32>( object.nodeUniform43 ) ) );
	ambientOcclusion = 1.0;
	ambientOcclusion = ( ambientOcclusion * AmbientOcclusion );
	nodeVar21 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar21 );
	nodeVar22 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar22 );
	let nodeConst38 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst38 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst38 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst38 ) ), vec3<f32>( nodeConst38 ) ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	totalDiffuse = mix( vec4<f32>( ( directDiffuse + indirectDiffuse ), 1.0 ), nodeConst31, Transmission ).xyz;
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	Output = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	output.m0 = Output;
	output.m1 = vec4<f32>( EmissiveColor, 1.0 );

	// result

	return output;

}
