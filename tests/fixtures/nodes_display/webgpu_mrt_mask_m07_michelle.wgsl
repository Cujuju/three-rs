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
@binding( 1 ) @group( 1 ) var nodeUniform4_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform8_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform8 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform11_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform11 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform17_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform17 : texture_2d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform22_sampler : sampler;
@binding( 10 ) @group( 1 ) var nodeUniform22 : texture_2d<f32>;
@binding( 11 ) @group( 1 ) var nodeUniform24_sampler : sampler;
@binding( 12 ) @group( 1 ) var nodeUniform24 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform9 : mat3x3<f32>,
	nodeUniform10 : f32,
	nodeUniform12 : mat3x3<f32>,
	nodeUniform14 : mat3x3<f32>,
	nodeUniform15 : f32,
	nodeUniform16 : vec3<f32>,
	nodeUniform18 : mat3x3<f32>,
	nodeUniform19 : f32,
	nodeUniform20 : vec3<f32>,
	nodeUniform21 : f32,
	nodeUniform23 : mat4x4<f32>,
	nodeUniform25 : mat3x3<f32>,
	nodeUniform26 : vec2<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform29 : f32,
	nodeUniform30 : f32,
	nodeUniform34 : f32,
	nodeUniform35 : f32,
	nodeUniform28 : vec3<f32>,
	nodeUniform32 : vec3<f32>,
	nodeUniform33 : vec3<f32>,
	nodeUniform27 : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> Metalness : f32;
var<private> nodeVar33 : vec4<f32>;
var<private> Roughness : f32;
var<private> nodeVar34 : vec4<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> IOR : f32;
var<private> SpecularColor : vec3<f32>;
var<private> nodeVar35 : vec4<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> nodeVar36 : f32;
var<private> tangentViewFrame : vec3<f32>;
var<private> NORMAL_tangentView : vec3<f32>;
var<private> bitangentViewFrame : vec3<f32>;
var<private> NORMAL_bitangentView : vec3<f32>;
var<private> NORMAL_TBNViewMatrix : mat3x3<f32>;
var<private> nodeVar37 : vec4<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar38 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar39 : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> nodeVar40 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> nodeVar41 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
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


fn fn4 ( color : vec4<f32> ) -> vec4<f32> {

	var nodeVar0 : vec4<f32>;


	if ( ( color.w == 0.0 ) ) {

		nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

	} else {

		nodeVar0 = vec4<f32>( ( color.xyz / vec3<f32>( color.w ) ), color.w );

	}


	return nodeVar0;

}


fn fn3 ( color : vec4<f32> ) -> vec4<f32> {

	


	return vec4<f32>( ( color.xyz * vec3<f32>( color.w ) ), color.w );

}




@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) v_positionViewDirection : vec3<f32>,
	@location( 3 ) nodeVarying5 : vec2<f32>,
	@builtin( front_facing ) isFront : bool ) -> OutputType {

	// flow
	// code

	nodeVar32 = textureSample( nodeUniform4, nodeUniform4_sampler, ( object.nodeUniform5 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	DiffuseColor = ( vec4<f32>( object.nodeUniform3, 1.0 ) * nodeVar32 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform6 );
	DiffuseColor.w = 1.0;
	nodeVar33 = textureSample( nodeUniform8, nodeUniform8_sampler, ( object.nodeUniform9 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	Metalness = ( object.nodeUniform7 * nodeVar33.z );
	nodeVar34 = textureSample( nodeUniform11, nodeUniform11_sampler, ( object.nodeUniform12 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst33 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( ( object.nodeUniform10 * nodeVar34.y ), 0.045 ) + max( max( nodeConst33.x, nodeConst33.y ), nodeConst33.z ) ), 1.0 );
	IOR = object.nodeUniform15;
	let nodeConst34 = ( ( IOR - 1.0 ) / ( IOR + 1.0 ) );
	nodeVar35 = textureSample( nodeUniform17, nodeUniform17_sampler, ( object.nodeUniform18 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	SpecularColor = ( min( ( vec3<f32>( ( nodeConst34 * nodeConst34 ) ) * ( object.nodeUniform16 * nodeVar35.xyz ) ), vec3<f32>( 1.0, 1.0, 1.0 ) ) * vec3<f32>( object.nodeUniform19 ) );
	SpecularColorBlended = mix( SpecularColor, DiffuseColor.xyz, Metalness );
	SpecularF90 = mix( object.nodeUniform19, 1.0, Metalness );
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - ( object.nodeUniform7 * nodeVar33.z ) ) ) );
	EmissiveColor = ( object.nodeUniform20 * vec3<f32>( object.nodeUniform21 ) );
	let nodeConst35 = ( ( f32( isFront ) * 2.0 ) - 1.0 );
	NORMAL_normalView = ( normalViewGeometry * vec3<f32>( nodeConst35 ) );
	let nodeConst36 = cross( - dpdy( v_positionView ), NORMAL_normalView );
	let nodeConst37 = dpdx( nodeVarying5 );
	let nodeConst38 = cross( NORMAL_normalView, dpdx( v_positionView ) );
	let nodeConst39 = - dpdy( nodeVarying5 );
	let nodeConst40 = ( ( nodeConst36 * vec3<f32>( nodeConst37.x ) ) + ( nodeConst38 * vec3<f32>( nodeConst39.x ) ) );
	let nodeConst41 = ( ( nodeConst36 * vec3<f32>( nodeConst37.y ) ) + ( nodeConst38 * vec3<f32>( nodeConst39.y ) ) );
	let nodeConst42 = max( dot( nodeConst40, nodeConst40 ), dot( nodeConst41, nodeConst41 ) );

	if ( ( nodeConst42 == 0.0 ) ) {

		nodeVar36 = 0.0;

	} else {

		nodeVar36 = inverseSqrt( nodeConst42 );

	}

	tangentViewFrame = ( nodeConst40 * vec3<f32>( nodeVar36 ) );
	NORMAL_tangentView = ( tangentViewFrame * vec3<f32>( nodeConst35 ) );
	bitangentViewFrame = ( nodeConst41 * vec3<f32>( nodeVar36 ) );
	NORMAL_bitangentView = ( bitangentViewFrame * vec3<f32>( nodeConst35 ) );
	NORMAL_TBNViewMatrix = mat3x3<f32>( NORMAL_tangentView, NORMAL_bitangentView, NORMAL_normalView );
	nodeVar37 = textureSample( nodeUniform24, nodeUniform24_sampler, ( object.nodeUniform25 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	let nodeConst43 = ( ( nodeVar37 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) );
	normalView = normalize( ( NORMAL_TBNViewMatrix * vec3<f32>( ( nodeConst43.xy * object.nodeUniform26 ), nodeConst43.z ) ) );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst44 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar38 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst44, 0.0 ).xy;
	let dfg = nodeVar38;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst45 = ( render.nodeUniform27 - v_positionView );
	let nodeConst46 = normalize( nodeConst45 );
	nodeVar39 = ( vec3<f32>( clamp( dot( normalView, nodeConst46 ), 0.0, 1.0 ) ) * ( ( render.nodeUniform28 * vec3<f32>( smoothstep( render.nodeUniform29, render.nodeUniform30, dot( nodeConst46, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform32 - render.nodeUniform33 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( fn54( length( nodeConst45 ), render.nodeUniform34, render.nodeUniform35 ) ) ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst47 = clamp( dot( positionViewDirection, normalize( ( nodeConst46 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst48 = exp2( ( ( ( nodeConst47 * -5.55473 ) - 6.98316 ) * nodeConst47 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar39 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst48 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst48 ) ) ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst49 = normalize( ( nodeConst46 + positionViewDirection ) );
	let nodeConst50 = clamp( dot( positionViewDirection, nodeConst49 ), 0.0, 1.0 );
	let nodeConst51 = exp2( ( ( ( nodeConst50 * -5.55473 ) - 6.98316 ) * nodeConst50 ) );
	let nodeConst52 = max( Roughness, 0.045 );
	let nodeConst53 = ( nodeConst52 * nodeConst52 );
	directSpecular = ( directSpecular + ( ( nodeVar39 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst51 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst51 ) ) ) * vec3<f32>( fn120( nodeConst53, clamp( dot( normalView, nodeConst46 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst53, clamp( dot( normalView, nodeConst49 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	nodeVar40 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar40 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar41 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar41 );
	let nodeConst54 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst54 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst54 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst54 ) ), vec3<f32>( nodeConst54 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	Output = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	let nodeConst55 = fn3( fn4( vec4<f32>( Output.xyz, clamp( Output.w, 0.0, 1.0 ) ) ) );
	output.m0 = nodeConst55;
	let nodeConst56 = ( Output + vec4<f32>( 1.0 ) );
	output.m1 = nodeConst56;

	// result

	return output;

}
