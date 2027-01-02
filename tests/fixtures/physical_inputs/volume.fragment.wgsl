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
@binding( 1 ) @group( 1 ) var nodeUniform16_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform16 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform18_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform18 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform13 : mat4x4<f32>,
	nodeUniform15 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform17 : vec2<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform20 : vec3<f32>,
	cameraPosition : vec3<f32>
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
var<private> normalWorld : vec3<f32>;
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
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
	@location( 1 ) v_positionWorld : vec3<f32>,
	@location( 2 ) v_positionViewDirection : vec3<f32>,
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
	EmissiveColor = ( object.nodeUniform9 * vec3<f32>( object.nodeUniform10 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst2 = normalize( ( render.cameraPosition - v_positionWorld ) );
	let nodeConst3 = fn135( normalWorld, nodeConst2, Thickness, IOR, object.nodeUniform15 );
	let nodeConst4 = ( render.cameraProjectionMatrix * ( render.cameraViewMatrix * vec4<f32>( ( v_positionWorld + nodeConst3 ), 1.0 ) ) );
	nodeVar0 = ( nodeConst4.xy / vec2<f32>( nodeConst4.w ) );
	nodeVar0 = ( nodeVar0 + vec2<f32>( 1.0 ) );
	nodeVar0 = ( nodeVar0 / vec2<f32>( 2.0 ) );
	nodeVar0 = vec2<f32>( nodeVar0.x, ( 1.0 - nodeVar0.y ) );
	let nodeConst5 = vec2<f32>( Roughness, clamp( dot( normalWorld, nodeConst2 ), 0.0, 1.0 ) );
	nodeVar1 = textureSampleLevel( nodeUniform16, nodeUniform16_sampler, nodeConst5, 0.0 ).xy;
	let nodeConst6 = ( DiffuseContribution * fn137( length( nodeConst3 ), AttenuationColor, AttenuationDistance ) );
	let cameraViewport = vec4<f32>( 0.0, 0.0, render.nodeUniform17.x, render.nodeUniform17.y );
	let nodeConst7 = ( ( ( nodeVar0 * cameraViewport.zw ) + cameraViewport.xy ) / render.nodeUniform17 );
	let nodeConst8 = ( log2( cameraViewport.z ) * fn136( Roughness, IOR ) );
	let nodeConst9 = vec4<f32>( vec2<f32>( textureDimensions( nodeUniform18, i32( nodeConst8 ) ) ), vec2<f32>( textureDimensions( nodeUniform18, i32( ( nodeConst8 + 1.0 ) ) ) ) );
	let nodeConst10 = ( ( vec4<f32>( vec3<f32>( nodeConst7, 0.0 ), 1.0 ).xyxy * nodeConst9 ) + vec4<f32>( 0.5 ) );
	let nodeConst11 = fract( nodeConst10 );
	let nodeConst12 = ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst11 * ( nodeConst11 * ( ( vec4<f32>( 3.0 ) * nodeConst11 ) - vec4<f32>( 6.0 ) ) ) ) + vec4<f32>( 4.0 ) ) );
	let nodeConst13 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst11 * ( ( nodeConst11 * ( ( - nodeConst11 ) + vec4<f32>( 3.0 ) ) ) - vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst12 );
	let nodeConst14 = floor( nodeConst10 );
	let nodeConst15 = ( vec4<f32>( 1.0 ) / nodeConst9 );
	let nodeConst16 = ( ( ( nodeConst14 + ( vec4<f32>( -1.0 ) + ( nodeConst12 / nodeConst13 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst15 );
	let nodeConst17 = floor( nodeConst8 );
	nodeVar2 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst16.xy, nodeConst17 );
	let nodeConst18 = ( vec4<f32>( 0.16666666666666666 ) * pow( nodeConst11, vec4<f32>( 3.0 ) ) );
	let nodeConst19 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst11 * ( ( nodeConst11 * ( ( vec4<f32>( -3.0 ) * nodeConst11 ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst18 );
	let nodeConst20 = ( ( ( nodeConst14 + ( vec4<f32>( 1.0 ) + ( nodeConst18 / nodeConst19 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst15 );
	nodeVar3 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, vec2<f32>( nodeConst20.xy.x, nodeConst16.xy.y ), nodeConst17 );
	nodeVar4 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, vec2<f32>( nodeConst16.xy.x, nodeConst20.xy.y ), nodeConst17 );
	nodeVar5 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst20.xy, nodeConst17 );
	let nodeConst21 = ceil( nodeConst8 );
	nodeVar6 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst16.zw, nodeConst21 );
	nodeVar7 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, vec2<f32>( nodeConst20.zw.x, nodeConst16.zw.y ), nodeConst21 );
	nodeVar8 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, vec2<f32>( nodeConst16.zw.x, nodeConst20.zw.y ), nodeConst21 );
	nodeVar9 = textureSampleLevel( nodeUniform18, nodeUniform18_sampler, nodeConst20.zw, nodeConst21 );
	let nodeConst22 = mix( ( ( vec4<f32>( nodeConst13.xy.y ) * ( ( vec4<f32>( nodeConst13.xy.x ) * nodeVar2 ) + ( vec4<f32>( nodeConst19.xy.x ) * nodeVar3 ) ) ) + ( vec4<f32>( nodeConst19.xy.y ) * ( ( vec4<f32>( nodeConst13.xy.x ) * nodeVar4 ) + ( vec4<f32>( nodeConst19.xy.x ) * nodeVar5 ) ) ) ), ( ( vec4<f32>( nodeConst13.zw.y ) * ( ( vec4<f32>( nodeConst13.zw.x ) * nodeVar6 ) + ( vec4<f32>( nodeConst19.zw.x ) * nodeVar7 ) ) ) + ( vec4<f32>( nodeConst19.zw.y ) * ( ( vec4<f32>( nodeConst13.zw.x ) * nodeVar8 ) + ( vec4<f32>( nodeConst19.zw.x ) * nodeVar9 ) ) ) ), fract( nodeConst8 ) );
	let nodeConst23 = vec4<f32>( ( ( vec3<f32>( 1.0 ) - ( ( SpecularColorBlended * vec3<f32>( nodeVar1.x ) ) + vec3<f32>( ( SpecularF90 * nodeVar1.y ) ) ) ) * ( nodeConst6 * nodeConst22.xyz ) ), ( 1.0 - ( ( 1.0 - nodeConst22.w ) * ( ( ( nodeConst6.x + nodeConst6.y ) + nodeConst6.z ) / 3.0 ) ) ) );
	DiffuseColor.w = ( DiffuseColor.w * mix( 1.0, nodeConst23.w, Transmission ) );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst24 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar10 = textureSampleLevel( nodeUniform16, nodeUniform16_sampler, nodeConst24, 0.0 ).xy;
	let dfg = nodeVar10;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst25 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform19 - render.nodeUniform20 ), 0.0 ) ).xyz );
	nodeVar11 = ( vec3<f32>( clamp( dot( normalView, nodeConst25 ), 0.0, 1.0 ) ) * render.nodeUniform21 );
	let nodeConst26 = clamp( dot( positionViewDirection, normalize( ( nodeConst25 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst27 = exp2( ( ( ( nodeConst26 * -5.55473 ) - 6.98316 ) * nodeConst26 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar11 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst27 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst27 ) ) ) ) ) );
	let nodeConst28 = normalize( ( nodeConst25 + positionViewDirection ) );
	let nodeConst29 = clamp( dot( positionViewDirection, nodeConst28 ), 0.0, 1.0 );
	let nodeConst30 = exp2( ( ( ( nodeConst29 * -5.55473 ) - 6.98316 ) * nodeConst29 ) );
	let nodeConst31 = max( Roughness, 0.045 );
	let nodeConst32 = ( nodeConst31 * nodeConst31 );
	directSpecular = ( directSpecular + ( ( nodeVar11 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst30 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst30 ) ) ) * vec3<f32>( fn120( nodeConst32, clamp( dot( normalView, nodeConst25 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst32, clamp( dot( normalView, nodeConst28 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	nodeVar12 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar12 );
	nodeVar13 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar13 );
	let nodeConst33 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst33 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst33 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst33 ) ), vec3<f32>( nodeConst33 ) ) );
	totalDiffuse = mix( vec4<f32>( ( directDiffuse + indirectDiffuse ), 1.0 ), nodeConst23, Transmission ).xyz;
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
