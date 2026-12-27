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
@binding( 1 ) @group( 1 ) var nodeUniform22_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform22 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform23_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform23 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform24_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform24 : texture_cube<f32>;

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
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : vec3<f32>,
	nodeUniform15 : f32,
	nodeUniform16 : mat4x4<f32>,
	nodeUniform21 : mat4x4<f32>,
	nodeUniform25 : mat4x4<f32>,
	nodeUniform27 : f32,
	nodeUniform28 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform18 : vec2<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraWorldMatrix : mat4x4<f32>,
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
var<private> Dispersion : f32;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar13 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn135 ( n : vec3<f32>, v : vec3<f32>, thickness : f32, ior : f32, modelMatrix : mat4x4<f32> ) -> vec3<f32> {

	


	return ( normalize( refract( ( - v ), normalize( n ), ( 1.0 / ior ) ) ) * ( vec3<f32>( thickness ) * vec3<f32>( length( modelMatrix[ 0u ].xyz ), length( modelMatrix[ 1u ].xyz ), length( modelMatrix[ 2u ].xyz ) ) ) );

}


fn fn136 ( roughness : f32, ior : f32 ) -> f32 {

	


	return ( roughness * clamp( ( ( ior * 2.0 ) - 2.0 ), 0.0, 1.0 ) );

}


fn fn137 ( transmissionDistance : f32, attenuationColor : vec3<f32>, attenuationDistance : f32 ) -> vec3<f32> {

	


	if ( ( attenuationDistance != 0.0 ) ) {

		return exp( ( ( - ( ( - log( attenuationColor ) ) / vec3<f32>( attenuationDistance ) ) ) * vec3<f32>( transmissionDistance ) ) );

	}


	return vec3<f32>( 1.0, 1.0, 1.0 );

}


fn fn126 ( specularColor : vec3<f32>, specularF90 : f32, dfg : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( ( specularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( specularF90 * dfg.y ) ) );
	let nodeConst1 = ( specularColor + ( ( vec3<f32>( 1.0 ) - specularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst2 = ( 1.0 - ( dfg.x + dfg.y ) );

	return ( nodeConst0 + ( ( ( nodeConst0 * nodeConst1 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst2 ) * nodeConst1 ) ) ) * vec3<f32>( nodeConst2 ) ) );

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
	Transmission = object.nodeUniform9;
	Thickness = object.nodeUniform10;
	AttenuationDistance = object.nodeUniform11;
	AttenuationColor = object.nodeUniform12;
	Dispersion = object.nodeUniform13;
	EmissiveColor = ( object.nodeUniform14 * vec3<f32>( object.nodeUniform15 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );
	nodeVar1 = vec3<f32>( 0.0, 0.0, 0.0 );
	var nodeVar2 : vec3<f32> = v_positionWorld;
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let cameraViewport = vec4<f32>( 0.0, 0.0, render.nodeUniform18.x, render.nodeUniform18.y );

	for ( var i : i32 = 0; i < 3; i ++ ) {

		let nodeConst2 = normalize( ( render.cameraPosition - nodeVar2 ) );
		let nodeConst3 = ( ( IOR - 1.0 ) * ( Dispersion * 0.025 ) );
		let nodeConst4 = fn135( normalWorld, nodeConst2, Thickness, vec3<f32>( ( IOR - nodeConst3 ), IOR, ( IOR + nodeConst3 ) )[ i ], object.nodeUniform21 );
		let nodeConst5 = ( render.cameraProjectionMatrix * ( render.cameraViewMatrix * vec4<f32>( ( nodeVar2 + nodeConst4 ), 1.0 ) ) );
		nodeVar3 = ( nodeConst5.xy / vec2<f32>( nodeConst5.w ) );
		nodeVar3 = ( nodeVar3 + vec2<f32>( 1.0 ) );
		nodeVar3 = ( nodeVar3 / vec2<f32>( 2.0 ) );
		nodeVar3 = vec2<f32>( nodeVar3.x, ( 1.0 - nodeVar3.y ) );
		let nodeConst6 = ( ( ( nodeVar3 * cameraViewport.zw ) + cameraViewport.xy ) / render.nodeUniform18 );
		let nodeConst7 = ( log2( cameraViewport.z ) * fn136( Roughness, vec3<f32>( ( IOR - nodeConst3 ), IOR, ( IOR + nodeConst3 ) )[ i ] ) );
		let nodeConst8 = vec4<f32>( vec2<f32>( textureDimensions( nodeUniform22, i32( nodeConst7 ) ) ), vec2<f32>( textureDimensions( nodeUniform22, i32( ( nodeConst7 + 1.0 ) ) ) ) );
		let nodeConst9 = ( ( vec4<f32>( vec3<f32>( nodeConst6, 0.0 ), 1.0 ).xyxy * nodeConst8 ) + vec4<f32>( 0.5 ) );
		let nodeConst10 = fract( nodeConst9 );
		let nodeConst11 = ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst10 * ( nodeConst10 * ( ( vec4<f32>( 3.0 ) * nodeConst10 ) - vec4<f32>( 6.0 ) ) ) ) + vec4<f32>( 4.0 ) ) );
		let nodeConst12 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst10 * ( ( nodeConst10 * ( ( - nodeConst10 ) + vec4<f32>( 3.0 ) ) ) - vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst11 );
		let nodeConst13 = floor( nodeConst9 );
		let nodeConst14 = ( vec4<f32>( 1.0 ) / nodeConst8 );
		let nodeConst15 = ( ( ( nodeConst13 + ( vec4<f32>( -1.0 ) + ( nodeConst11 / nodeConst12 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst14 );
		let nodeConst16 = floor( nodeConst7 );
		nodeVar4 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst15.xy, nodeConst16 );
		let nodeConst17 = ( vec4<f32>( 0.16666666666666666 ) * pow( nodeConst10, vec4<f32>( 3.0 ) ) );
		let nodeConst18 = ( ( vec4<f32>( 0.16666666666666666 ) * ( ( nodeConst10 * ( ( nodeConst10 * ( ( vec4<f32>( -3.0 ) * nodeConst10 ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 3.0 ) ) ) + vec4<f32>( 1.0 ) ) ) + nodeConst17 );
		let nodeConst19 = ( ( ( nodeConst13 + ( vec4<f32>( 1.0 ) + ( nodeConst17 / nodeConst18 ) ) ) - vec4<f32>( 0.5 ) ) * nodeConst14 );
		nodeVar5 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec2<f32>( nodeConst19.xy.x, nodeConst15.xy.y ), nodeConst16 );
		nodeVar6 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec2<f32>( nodeConst15.xy.x, nodeConst19.xy.y ), nodeConst16 );
		nodeVar7 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst19.xy, nodeConst16 );
		let nodeConst20 = ceil( nodeConst7 );
		nodeVar8 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst15.zw, nodeConst20 );
		nodeVar9 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec2<f32>( nodeConst19.zw.x, nodeConst15.zw.y ), nodeConst20 );
		nodeVar10 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec2<f32>( nodeConst15.zw.x, nodeConst19.zw.y ), nodeConst20 );
		nodeVar11 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst19.zw, nodeConst20 );
		let nodeConst21 = mix( ( ( vec4<f32>( nodeConst12.xy.y ) * ( ( vec4<f32>( nodeConst12.xy.x ) * nodeVar4 ) + ( vec4<f32>( nodeConst18.xy.x ) * nodeVar5 ) ) ) + ( vec4<f32>( nodeConst18.xy.y ) * ( ( vec4<f32>( nodeConst12.xy.x ) * nodeVar6 ) + ( vec4<f32>( nodeConst18.xy.x ) * nodeVar7 ) ) ) ), ( ( vec4<f32>( nodeConst12.zw.y ) * ( ( vec4<f32>( nodeConst12.zw.x ) * nodeVar8 ) + ( vec4<f32>( nodeConst18.zw.x ) * nodeVar9 ) ) ) + ( vec4<f32>( nodeConst18.zw.y ) * ( ( vec4<f32>( nodeConst12.zw.x ) * nodeVar10 ) + ( vec4<f32>( nodeConst18.zw.x ) * nodeVar11 ) ) ) ), fract( nodeConst7 ) );
		nodeVar0[ i ] = nodeConst21[ i ];
		nodeVar0.w = ( nodeVar0.w + nodeConst21.w );
		nodeVar1[ i ] = ( DiffuseContribution[ i ] * fn137( length( nodeConst4 ), AttenuationColor, AttenuationDistance )[ i ] );

	}

	nodeVar0.w = ( nodeVar0.w / 3.0 );
	let nodeConst2 = normalize( ( render.cameraPosition - nodeVar2 ) );
	let nodeConst22 = vec2<f32>( Roughness, clamp( dot( normalWorld, nodeConst2 ), 0.0, 1.0 ) );
	nodeVar12 = textureSampleLevel( nodeUniform23, nodeUniform23_sampler, nodeConst22, 0.0 ).xy;
	let nodeConst23 = vec4<f32>( ( ( vec3<f32>( 1.0 ) - ( ( SpecularColorBlended * vec3<f32>( nodeVar12.x ) ) + vec3<f32>( ( SpecularF90 * nodeVar12.y ) ) ) ) * ( nodeVar1 * nodeVar0.xyz ) ), ( 1.0 - ( ( 1.0 - nodeVar0.w ) * ( ( ( nodeVar1.x + nodeVar1.y ) + nodeVar1.z ) / 3.0 ) ) ) );
	DiffuseColor.w = ( DiffuseColor.w * mix( 1.0, nodeConst23.w, Transmission ) );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst24 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar13 = textureSampleLevel( nodeUniform23, nodeUniform23_sampler, nodeConst24, 0.0 ).xy;
	let dfg = nodeVar13;
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst25 = normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), normalView ), normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) ), 0.0 ) ).xyz );
	let nodeConst26 = ( object.nodeUniform25 * vec4<f32>( nodeConst25, 1.0 ) );
	let nodeConst27 = clamp( Roughness, 0.0, 1.0 );
	nodeVar14 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, vec3<f32>( ( - nodeConst26.x ), nodeConst26.yz ), ( ( object.nodeUniform27 * nodeConst27 ) * ( 2.0 - nodeConst27 ) ) );
	radiance = ( radiance + ( nodeVar14.xyz * vec3<f32>( object.nodeUniform28 ) ) );
	let nodeConst28 = ( object.nodeUniform25 * vec4<f32>( normalWorld, 1.0 ) );
	let nodeConst29 = clamp( 1.0, 0.0, 1.0 );
	nodeVar15 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, vec3<f32>( ( - nodeConst28.x ), nodeConst28.yz ), ( ( object.nodeUniform27 * nodeConst29 ) * ( 2.0 - nodeConst29 ) ) );
	irradiance = ( irradiance + ( ( nodeVar15.xyz * vec3<f32>( 3.141592653589793 ) ) * vec3<f32>( object.nodeUniform28 ) ) );
	nodeVar16 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar16 );
	nodeVar17 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar17 );
	let nodeConst30 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst30 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst30 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst30 ) ), vec3<f32>( nodeConst30 ) ) );
	totalDiffuse = mix( vec4<f32>( ( directDiffuse + indirectDiffuse ), 1.0 ), nodeConst23, Transmission ).xyz;
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
