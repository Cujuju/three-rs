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
@binding( 1 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform9_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform9 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform11_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform11 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform12_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform12 : texture_2d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform22_sampler : sampler;
@binding( 10 ) @group( 1 ) var nodeUniform22 : texture_cube<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform3 : mat3x3<f32>,
	nodeUniform4 : f32,
	nodeUniform6 : mat3x3<f32>,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform10 : mat4x4<f32>,
	nodeUniform23 : mat4x4<f32>,
	nodeUniform25 : f32,
	nodeUniform26 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform13 : vec3<f32>,
	nodeUniform17 : vec3<f32>,
	nodeUniform16 : vec3<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform20 : vec3<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform19 : vec3<f32>,
	cameraWorldMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Metalness : f32;
var<private> Roughness : f32;
var<private> nodeVar0 : vec4<f32>;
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
var<private> nodeVar1 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : mat3x3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : mat3x3<f32>;
var<private> nodeVar15 : vec3<f32>;
var<private> reflectVector : vec3<f32>;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : vec3<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec3<f32>;
var<private> nodeVar20 : vec3<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec3<f32>;
var<private> nodeVar23 : vec3<f32>;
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
	@location( 3 ) v_positionWorld : vec3<f32>,
	@location( 4 ) nodeVarying6 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	let nodeConst0 = 1.0;
	Metalness = nodeConst0;
	nodeVar0 = textureSample( nodeUniform2, nodeUniform2_sampler, ( object.nodeUniform3 * vec3<f32>( nodeVarying6, 1.0 ) ).xy );
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst1 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( ( nodeVar0 * vec4<f32>( object.nodeUniform4 ) ).x, 0.045 ) + max( max( nodeConst1.x, nodeConst1.y ), nodeConst1.z ) ), 1.0 );
	SpecularColor = vec3<f32>( 0.04, 0.04, 0.04 );
	SpecularColorBlended = mix( vec3<f32>( 0.04, 0.04, 0.04 ), DiffuseColor.xyz, Metalness );
	SpecularF90 = 1.0;
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - nodeConst0 ) ) );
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
	let nodeConst2 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar1 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst2, 0.0 ).xy;
	let dfg = nodeVar1;
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	nodeVar2 = v_positionView;
	let nodeConst3 = fn128( normalView, positionViewDirection, Roughness );
	nodeVar3 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, nodeConst3, 0.0 );
	nodeVar4 = nodeVar3;
	nodeVar5 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, nodeConst3, 0.0 );
	nodeVar6 = nodeVar5;
	nodeVar7 = mat3x3<f32>( vec3<f32>( nodeVar4.x, 0.0, nodeVar4.y ), vec3<f32>( 0.0, 1.0, 0.0 ), vec3<f32>( nodeVar4.z, 0.0, nodeVar4.w ) );
	nodeVar8 = ( ( SpecularColorBlended * vec3<f32>( nodeVar6.x ) ) + ( ( vec3<f32>( SpecularF90 ) - SpecularColorBlended ) * vec3<f32>( nodeVar6.y ) ) );
	let nodeConst4 = ( ( render.nodeUniform14 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform16, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform17, 0.0 ) ).xyz );
	let nodeConst5 = ( ( render.nodeUniform14 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform16, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform17, 0.0 ) ).xyz );
	let nodeConst6 = ( ( render.nodeUniform14 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform16, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform17, 0.0 ) ).xyz );
	let nodeConst7 = ( ( render.nodeUniform14 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform16, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform17, 0.0 ) ).xyz );
	directSpecular = ( directSpecular + ( ( render.nodeUniform13 * nodeVar8 ) * fn131( normalView, positionViewDirection, nodeVar2, nodeVar7, nodeConst4, nodeConst5, nodeConst6, nodeConst7 ) ) );
	directDiffuse = ( directDiffuse + ( ( render.nodeUniform13 * DiffuseContribution ) * fn131( normalView, positionViewDirection, nodeVar2, mat3x3<f32>( 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0 ), nodeConst4, nodeConst5, nodeConst6, nodeConst7 ) ) );
	nodeVar9 = v_positionView;
	let nodeConst8 = fn128( normalView, positionViewDirection, Roughness );
	nodeVar10 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, nodeConst8, 0.0 );
	nodeVar11 = nodeVar10;
	nodeVar12 = textureSampleLevel( nodeUniform12, nodeUniform12_sampler, nodeConst8, 0.0 );
	nodeVar13 = nodeVar12;
	nodeVar14 = mat3x3<f32>( vec3<f32>( nodeVar11.x, 0.0, nodeVar11.y ), vec3<f32>( 0.0, 1.0, 0.0 ), vec3<f32>( nodeVar11.z, 0.0, nodeVar11.w ) );
	nodeVar15 = ( ( SpecularColorBlended * vec3<f32>( nodeVar13.x ) ) + ( ( vec3<f32>( SpecularF90 ) - SpecularColorBlended ) * vec3<f32>( nodeVar13.y ) ) );
	let nodeConst9 = ( ( render.nodeUniform19 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform20, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform21, 0.0 ) ).xyz );
	let nodeConst10 = ( ( render.nodeUniform19 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform20, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform21, 0.0 ) ).xyz );
	let nodeConst11 = ( ( render.nodeUniform19 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform20, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform21, 0.0 ) ).xyz );
	let nodeConst12 = ( ( render.nodeUniform19 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform20, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform21, 0.0 ) ).xyz );
	directSpecular = ( directSpecular + ( ( render.nodeUniform18 * nodeVar15 ) * fn131( normalView, positionViewDirection, nodeVar9, nodeVar14, nodeConst9, nodeConst10, nodeConst11, nodeConst12 ) ) );
	directDiffuse = ( directDiffuse + ( ( render.nodeUniform18 * DiffuseContribution ) * fn131( normalView, positionViewDirection, nodeVar9, mat3x3<f32>( 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0 ), nodeConst9, nodeConst10, nodeConst11, nodeConst12 ) ) );
	reflectVector = normalize( ( render.cameraWorldMatrix * vec4<f32>( reflect( ( - positionViewDirection ), normalView ), 0.0 ) ).xyz );
	let nodeConst13 = normalize( reflectVector );
	const nodeConst14 = ( vec3<f32>( 200.0, 200.0, 100.0 ) * vec3<f32>( 0.5 ) );
	let nodeConst15 = ( nodeConst13 >= vec3<f32>( 0.0 ) );

	nodeVar16 = select( ( - nodeConst14 ), nodeConst14, nodeConst15 );


	nodeVar17 = select( min( nodeConst13, vec3<f32>( ( - 0.000001 ) ) ), max( nodeConst13, vec3<f32>( 0.000001 ) ), nodeConst15 );

	let nodeConst16 = ( ( ( nodeVar16 + vec3<f32>( 0.0, -50.0, 0.0 ) ) - v_positionWorld ) / nodeVar17 );
	let nodeConst17 = min( min( nodeConst16.x, nodeConst16.y ), nodeConst16.z );
	let nodeConst18 = ( object.nodeUniform23 * vec4<f32>( ( ( v_positionWorld + ( nodeConst13 * vec3<f32>( nodeConst17 ) ) ) - vec3<f32>( 0.0, -50.0, 0.0 ) ), 1.0 ) );
	let nodeConst19 = clamp( Roughness, 0.0, 1.0 );
	nodeVar18 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec3<f32>( ( - nodeConst18.x ), nodeConst18.yz ), ( ( object.nodeUniform25 * nodeConst19 ) * ( 2.0 - nodeConst19 ) ) );
	radiance = ( radiance + ( nodeVar18.xyz * vec3<f32>( object.nodeUniform26 ) ) );
	let nodeConst20 = normalize( reflectVector );
	const nodeConst21 = ( vec3<f32>( 200.0, 200.0, 100.0 ) * vec3<f32>( 0.5 ) );
	let nodeConst22 = ( nodeConst20 >= vec3<f32>( 0.0 ) );

	nodeVar19 = select( ( - nodeConst21 ), nodeConst21, nodeConst22 );


	nodeVar20 = select( min( nodeConst20, vec3<f32>( ( - 0.000001 ) ) ), max( nodeConst20, vec3<f32>( 0.000001 ) ), nodeConst22 );

	let nodeConst23 = ( ( ( nodeVar19 + vec3<f32>( 0.0, -50.0, 0.0 ) ) - v_positionWorld ) / nodeVar20 );
	let nodeConst24 = min( min( nodeConst23.x, nodeConst23.y ), nodeConst23.z );
	let nodeConst25 = ( object.nodeUniform23 * vec4<f32>( ( ( v_positionWorld + ( nodeConst20 * vec3<f32>( nodeConst24 ) ) ) - vec3<f32>( 0.0, -50.0, 0.0 ) ), 1.0 ) );
	let nodeConst26 = clamp( 1.0, 0.0, 1.0 );
	nodeVar21 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec3<f32>( ( - nodeConst25.x ), nodeConst25.yz ), ( ( object.nodeUniform25 * nodeConst26 ) * ( 2.0 - nodeConst26 ) ) );
	irradiance = ( irradiance + ( ( nodeVar21.xyz * vec3<f32>( 3.141592653589793 ) ) * vec3<f32>( object.nodeUniform26 ) ) );
	nodeVar22 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar22 );
	nodeVar23 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar23 );
	let nodeConst27 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst27 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst27 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst27 ) ), vec3<f32>( nodeConst27 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
