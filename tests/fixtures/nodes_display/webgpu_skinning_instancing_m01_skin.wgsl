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
@binding( 1 ) @group( 1 ) var nodeUniform15_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform15 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform7 : u32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform12 : mat3x3<f32>,
	nodeUniform13 : vec3<f32>,
	nodeUniform14 : f32,
	nodeUniform16 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform8 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform22 : vec3<f32>,
	nodeUniform23 : f32,
	nodeUniform24 : f32,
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
var<private> nodeVar32 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar33 : vec3<f32>;
var<private> nodeVar34 : vec3<f32>;
var<private> nodeVar35 : vec3<f32>;
var<private> nodeVar36 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn5 ( seed : u32 ) -> f32 {

	

	let nodeConst0 = ( ( seed * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );

	return ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );

}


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




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) @interpolate(flat, either) nodeVarying5 : u32 ) -> OutputStruct {

	// flow
	// code

	let nodeConst34 = ( ( nodeVarying5 * 4u ) + ( object.nodeUniform7 ^ 0u ) );
	let nodeConst35 = ( ( sin( ( ( ( render.nodeUniform8 * 0.1 ) + 0.75 ) * 6.283185307179586 ) ) * 0.5 ) + 0.5 );
	DiffuseColor = vec4<f32>( mix( vec3<f32>( 1.0, 1.0, 1.0 ), mix( vec4<f32>( 0.0, 0.0, 0.0, 1.0 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst34 ), fn5( ( nodeConst34 + 1u ) ), fn5( ( nodeConst34 + 2u ) ), fn5( ( nodeConst34 + 3u ) ) ) ).xyz, nodeConst35 ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform9 );
	DiffuseColor.w = 1.0;
	let nodeConst36 = ( ( nodeVarying5 * 4u ) + ( object.nodeUniform7 ^ 2246822507u ) );
	let nodeConst37 = mix( 0.0, mix( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), vec4<f32>( 1.0, 1.0, 1.0, 1.0 ), vec4<f32>( fn5( nodeConst36 ), fn5( ( nodeConst36 + 1u ) ), fn5( ( nodeConst36 + 2u ) ), fn5( ( nodeConst36 + 3u ) ) ) ).x, nodeConst35 );
	Metalness = nodeConst37;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst38 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( object.nodeUniform10, 0.045 ) + max( max( nodeConst38.x, nodeConst38.y ), nodeConst38.z ) ), 1.0 );
	SpecularColor = vec3<f32>( 0.04, 0.04, 0.04 );
	SpecularColorBlended = mix( vec3<f32>( 0.04, 0.04, 0.04 ), DiffuseColor.xyz, Metalness );
	SpecularF90 = 1.0;
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - nodeConst37 ) ) );
	EmissiveColor = ( object.nodeUniform13 * vec3<f32>( object.nodeUniform14 ) );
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
	let nodeConst39 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar32 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, nodeConst39, 0.0 ).xy;
	let dfg = nodeVar32;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst40 = ( render.nodeUniform17 - v_positionView );
	let nodeConst41 = normalize( nodeConst40 );
	nodeVar33 = ( vec3<f32>( clamp( dot( normalView, nodeConst41 ), 0.0, 1.0 ) ) * ( render.nodeUniform18 * vec3<f32>( fn54( length( nodeConst40 ), render.nodeUniform19, render.nodeUniform20 ) ) ) );
	let nodeConst42 = clamp( dot( positionViewDirection, normalize( ( nodeConst41 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst43 = exp2( ( ( ( nodeConst42 * -5.55473 ) - 6.98316 ) * nodeConst42 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar33 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst43 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst43 ) ) ) ) ) );
	let nodeConst44 = normalize( ( nodeConst41 + positionViewDirection ) );
	let nodeConst45 = clamp( dot( positionViewDirection, nodeConst44 ), 0.0, 1.0 );
	let nodeConst46 = exp2( ( ( ( nodeConst45 * -5.55473 ) - 6.98316 ) * nodeConst45 ) );
	let nodeConst47 = max( Roughness, 0.045 );
	let nodeConst48 = ( nodeConst47 * nodeConst47 );
	directSpecular = ( directSpecular + ( ( nodeVar33 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst46 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst46 ) ) ) * vec3<f32>( fn120( nodeConst48, clamp( dot( normalView, nodeConst41 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst48, clamp( dot( normalView, nodeConst44 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	let nodeConst49 = ( render.nodeUniform21 - v_positionView );
	let nodeConst50 = normalize( nodeConst49 );
	nodeVar34 = ( vec3<f32>( clamp( dot( normalView, nodeConst50 ), 0.0, 1.0 ) ) * ( render.nodeUniform22 * vec3<f32>( fn54( length( nodeConst49 ), render.nodeUniform23, render.nodeUniform24 ) ) ) );
	let nodeConst51 = clamp( dot( positionViewDirection, normalize( ( nodeConst50 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst52 = exp2( ( ( ( nodeConst51 * -5.55473 ) - 6.98316 ) * nodeConst51 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar34 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst52 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst52 ) ) ) ) ) );
	let nodeConst53 = normalize( ( nodeConst50 + positionViewDirection ) );
	let nodeConst54 = clamp( dot( positionViewDirection, nodeConst53 ), 0.0, 1.0 );
	let nodeConst55 = exp2( ( ( ( nodeConst54 * -5.55473 ) - 6.98316 ) * nodeConst54 ) );
	let nodeConst56 = max( Roughness, 0.045 );
	let nodeConst57 = ( nodeConst56 * nodeConst56 );
	directSpecular = ( directSpecular + ( ( nodeVar34 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst55 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst55 ) ) ) * vec3<f32>( fn120( nodeConst57, clamp( dot( normalView, nodeConst50 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst57, clamp( dot( normalView, nodeConst53 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	nodeVar35 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar35 );
	nodeVar36 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar36 );
	let nodeConst58 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst58 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst58 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst58 ) ), vec3<f32>( nodeConst58 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
