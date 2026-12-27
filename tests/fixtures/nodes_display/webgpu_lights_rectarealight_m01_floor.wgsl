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
@binding( 1 ) @group( 1 ) var nodeUniform7_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform7 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform9_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform9 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform10_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform10 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform4 : mat3x3<f32>,
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : f32,
	nodeUniform8 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform11 : vec3<f32>,
	nodeUniform15 : vec3<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform16 : vec3<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform20 : vec3<f32>,
	nodeUniform23 : vec3<f32>,
	nodeUniform22 : vec3<f32>,
	nodeUniform12 : vec3<f32>,
	nodeUniform17 : vec3<f32>,
	nodeUniform21 : vec3<f32>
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
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : mat3x3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : mat3x3<f32>;
var<private> nodeVar14 : vec3<f32>;
var<private> nodeVar15 : vec3<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : mat3x3<f32>;
var<private> nodeVar21 : vec3<f32>;
var<private> nodeVar22 : vec3<f32>;
var<private> nodeVar23 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
fn fn55 ( coord : vec2<f32> ) -> f32 {

	

	let nodeConst0 = ( coord * vec2<f32>( 2.0 ) );

	return sign( tsl_mod_float( ( floor( nodeConst0.x ) + floor( nodeConst0.y ) ), 2.0 ) );

}


fn fn126 ( specularColor : vec3<f32>, specularF90 : f32, dfg : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( ( specularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( specularF90 * dfg.y ) ) );
	let nodeConst1 = ( specularColor + ( ( vec3<f32>( 1.0 ) - specularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst2 = ( 1.0 - ( dfg.x + dfg.y ) );

	return ( nodeConst0 + ( ( ( nodeConst0 * nodeConst1 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst2 ) * nodeConst1 ) ) ) * vec3<f32>( nodeConst2 ) ) );

}


fn fn128 ( N : vec3<f32>, V : vec3<f32>, roughness : f32 ) -> vec2<f32> {

	

	var nodeVar0 : vec2<f32> = vec2<f32>( roughness, sqrt( ( 1.0 - clamp( dot( N, V ), 0.0, 1.0 ) ) ) );
	nodeVar0 = ( ( nodeVar0 * vec2<f32>( 0.984375 ) ) + vec2<f32>( 0.0078125 ) );

	return nodeVar0;

}


fn fn130 ( v1 : vec3<f32>, v2 : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;

	let nodeConst0 = dot( v1, v2 );
	nodeVar0 = abs( nodeConst0 );
	nodeVar1 = ( ( ( ( nodeVar0 * 0.0145206 ) + 0.4965155 ) * nodeVar0 ) + 0.8543985 );
	nodeVar2 = ( ( ( nodeVar0 + 4.1616724 ) * nodeVar0 ) + 3.417594 );

	if ( ( nodeConst0 > 0.0 ) ) {

		let nodeConst1 = ( nodeVar1 / nodeVar2 );
		nodeVar3 = nodeConst1;

	} else {

		let nodeConst1 = ( nodeVar1 / nodeVar2 );
		nodeVar3 = ( ( inverseSqrt( max( ( 1.0 - ( nodeConst0 * nodeConst0 ) ), 1e-7 ) ) * 0.5 ) - nodeConst1 );

	}


	return ( cross( v1, v2 ) * vec3<f32>( nodeVar3 ) );

}


fn fn129 ( f : vec3<f32> ) -> f32 {

	

	let nodeConst0 = length( f );

	return max( ( ( ( nodeConst0 * nodeConst0 ) + f.z ) / ( nodeConst0 + 1.0 ) ), 0.0 );

}


fn fn131 ( N : vec3<f32>, V : vec3<f32>, P : vec3<f32>, mInv : mat3x3<f32>, p0 : vec3<f32>, p1 : vec3<f32>, p2 : vec3<f32>, p3 : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : vec3<f32>;
	var nodeVar2 : vec3<f32>;
	var nodeVar3 : mat3x3<f32>;
	var nodeVar4 : vec3<f32>;
	var nodeVar5 : vec3<f32>;
	var nodeVar6 : vec3<f32>;
	var nodeVar7 : vec3<f32>;
	var nodeVar8 : vec3<f32>;

	nodeVar0 = ( p1 - p0 );
	nodeVar1 = ( p3 - p0 );
	nodeVar2 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( dot( cross( nodeVar0, nodeVar1 ), ( P - p0 ) ) >= 0.0 ) ) {

		let nodeConst0 = normalize( ( V - ( N * vec3<f32>( dot( V, N ) ) ) ) );
		nodeVar3 = ( mInv * transpose( mat3x3<f32>( nodeConst0, ( - cross( N, nodeConst0 ) ), N ) ) );
		nodeVar4 = normalize( ( nodeVar3 * ( p0 - P ) ) );
		nodeVar5 = normalize( ( nodeVar3 * ( p1 - P ) ) );
		nodeVar6 = normalize( ( nodeVar3 * ( p2 - P ) ) );
		nodeVar7 = normalize( ( nodeVar3 * ( p3 - P ) ) );
		nodeVar8 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar8 = ( nodeVar8 + fn130( nodeVar4, nodeVar5 ) );
		nodeVar8 = ( nodeVar8 + fn130( nodeVar5, nodeVar6 ) );
		nodeVar8 = ( nodeVar8 + fn130( nodeVar6, nodeVar7 ) );
		nodeVar8 = ( nodeVar8 + fn130( nodeVar7, nodeVar4 ) );
		nodeVar2 = vec3<f32>( fn129( nodeVar8 ) );
		

	}


	return nodeVar2;

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) nodeVarying5 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	Metalness = object.nodeUniform2;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst0 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( fn55( ( nodeVarying5 * vec2<f32>( 400.0 ) ) ), 0.045 ) + max( max( nodeConst0.x, nodeConst0.y ), nodeConst0.z ) ), 1.0 );
	SpecularColor = vec3<f32>( 0.04, 0.04, 0.04 );
	SpecularColorBlended = mix( vec3<f32>( 0.04, 0.04, 0.04 ), DiffuseColor.xyz, Metalness );
	SpecularF90 = 1.0;
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform2 ) ) );
	EmissiveColor = ( object.nodeUniform5 * vec3<f32>( object.nodeUniform6 ) );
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
	nodeVar0 = textureSampleLevel( nodeUniform7, nodeUniform7_sampler, nodeConst1, 0.0 ).xy;
	let dfg = nodeVar0;
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	nodeVar1 = v_positionView;
	let nodeConst2 = fn128( normalView, positionViewDirection, Roughness );
	nodeVar2 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst2, 0.0 );
	nodeVar3 = nodeVar2;
	nodeVar4 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst2, 0.0 );
	nodeVar5 = nodeVar4;
	nodeVar6 = mat3x3<f32>( vec3<f32>( nodeVar3.x, 0.0, nodeVar3.y ), vec3<f32>( 0.0, 1.0, 0.0 ), vec3<f32>( nodeVar3.z, 0.0, nodeVar3.w ) );
	nodeVar7 = ( ( SpecularColorBlended * vec3<f32>( nodeVar5.x ) ) + ( ( vec3<f32>( SpecularF90 ) - SpecularColorBlended ) * vec3<f32>( nodeVar5.y ) ) );
	let nodeConst3 = ( ( render.nodeUniform12 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform14, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform15, 0.0 ) ).xyz );
	let nodeConst4 = ( ( render.nodeUniform12 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform14, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform15, 0.0 ) ).xyz );
	let nodeConst5 = ( ( render.nodeUniform12 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform14, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform15, 0.0 ) ).xyz );
	let nodeConst6 = ( ( render.nodeUniform12 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform14, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform15, 0.0 ) ).xyz );
	directSpecular = ( directSpecular + ( ( render.nodeUniform11 * nodeVar7 ) * fn131( normalView, positionViewDirection, nodeVar1, nodeVar6, nodeConst3, nodeConst4, nodeConst5, nodeConst6 ) ) );
	directDiffuse = ( directDiffuse + ( ( render.nodeUniform11 * DiffuseContribution ) * fn131( normalView, positionViewDirection, nodeVar1, mat3x3<f32>( 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0 ), nodeConst3, nodeConst4, nodeConst5, nodeConst6 ) ) );
	nodeVar8 = v_positionView;
	let nodeConst7 = fn128( normalView, positionViewDirection, Roughness );
	nodeVar9 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst7, 0.0 );
	nodeVar10 = nodeVar9;
	nodeVar11 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst7, 0.0 );
	nodeVar12 = nodeVar11;
	nodeVar13 = mat3x3<f32>( vec3<f32>( nodeVar10.x, 0.0, nodeVar10.y ), vec3<f32>( 0.0, 1.0, 0.0 ), vec3<f32>( nodeVar10.z, 0.0, nodeVar10.w ) );
	nodeVar14 = ( ( SpecularColorBlended * vec3<f32>( nodeVar12.x ) ) + ( ( vec3<f32>( SpecularF90 ) - SpecularColorBlended ) * vec3<f32>( nodeVar12.y ) ) );
	let nodeConst8 = ( ( render.nodeUniform17 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform18, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform19, 0.0 ) ).xyz );
	let nodeConst9 = ( ( render.nodeUniform17 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform18, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform19, 0.0 ) ).xyz );
	let nodeConst10 = ( ( render.nodeUniform17 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform18, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform19, 0.0 ) ).xyz );
	let nodeConst11 = ( ( render.nodeUniform17 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform18, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform19, 0.0 ) ).xyz );
	directSpecular = ( directSpecular + ( ( render.nodeUniform16 * nodeVar14 ) * fn131( normalView, positionViewDirection, nodeVar8, nodeVar13, nodeConst8, nodeConst9, nodeConst10, nodeConst11 ) ) );
	directDiffuse = ( directDiffuse + ( ( render.nodeUniform16 * DiffuseContribution ) * fn131( normalView, positionViewDirection, nodeVar8, mat3x3<f32>( 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0 ), nodeConst8, nodeConst9, nodeConst10, nodeConst11 ) ) );
	nodeVar15 = v_positionView;
	let nodeConst12 = fn128( normalView, positionViewDirection, Roughness );
	nodeVar16 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst12, 0.0 );
	nodeVar17 = nodeVar16;
	nodeVar18 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst12, 0.0 );
	nodeVar19 = nodeVar18;
	nodeVar20 = mat3x3<f32>( vec3<f32>( nodeVar17.x, 0.0, nodeVar17.y ), vec3<f32>( 0.0, 1.0, 0.0 ), vec3<f32>( nodeVar17.z, 0.0, nodeVar17.w ) );
	nodeVar21 = ( ( SpecularColorBlended * vec3<f32>( nodeVar19.x ) ) + ( ( vec3<f32>( SpecularF90 ) - SpecularColorBlended ) * vec3<f32>( nodeVar19.y ) ) );
	let nodeConst13 = ( ( render.nodeUniform21 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform22, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform23, 0.0 ) ).xyz );
	let nodeConst14 = ( ( render.nodeUniform21 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform22, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform23, 0.0 ) ).xyz );
	let nodeConst15 = ( ( render.nodeUniform21 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform22, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform23, 0.0 ) ).xyz );
	let nodeConst16 = ( ( render.nodeUniform21 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform22, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform23, 0.0 ) ).xyz );
	directSpecular = ( directSpecular + ( ( render.nodeUniform20 * nodeVar21 ) * fn131( normalView, positionViewDirection, nodeVar15, nodeVar20, nodeConst13, nodeConst14, nodeConst15, nodeConst16 ) ) );
	directDiffuse = ( directDiffuse + ( ( render.nodeUniform20 * DiffuseContribution ) * fn131( normalView, positionViewDirection, nodeVar15, mat3x3<f32>( 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0 ), nodeConst13, nodeConst14, nodeConst15, nodeConst16 ) ) );
	nodeVar22 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar22 );
	nodeVar23 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar23 );
	let nodeConst17 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst17 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst17 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst17 ) ), vec3<f32>( nodeConst17 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
