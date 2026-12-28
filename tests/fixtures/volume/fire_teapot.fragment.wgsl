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
@binding( 1 ) @group( 1 ) var nodeUniform17_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform17 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform37_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform37 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform42_sampler : sampler_comparison;
@binding( 6 ) @group( 1 ) var nodeUniform42 : texture_depth_2d;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform16 : f32,
	nodeUniform18 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform7 : f32,
	nodeUniform13 : f32,
	nodeUniform12 : f32,
	nodeUniform21 : vec3<f32>,
	nodeUniform14 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform8 : vec3<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform11 : f32,
	nodeUniform28 : f32,
	nodeUniform29 : f32,
	nodeUniform30 : f32,
	nodeUniform31 : f32,
	nodeUniform32 : f32,
	nodeUniform24 : f32,
	nodeUniform25 : f32,
	nodeUniform27 : f32,
	nodeUniform26 : f32,
	nodeUniform23 : f32,
	nodeUniform22 : vec3<f32>,
	nodeUniform15 : f32,
	nodeUniform20 : f32,
	nodeUniform10 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform33 : f32,
	nodeUniform34 : f32,
	nodeUniform46 : f32,
	nodeUniform47 : f32,
	nodeUniform50 : f32,
	nodeUniform51 : f32,
	nodeUniform36 : vec3<f32>,
	nodeUniform48 : vec3<f32>,
	nodeUniform49 : vec3<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform35 : vec3<f32>,
	nodeUniform38 : mat4x4<f32>,
	nodeUniform40 : f32,
	nodeUniform41 : f32,
	nodeUniform43 : f32,
	nodeUniform44 : vec2<f32>,
	nodeUniform45 : f32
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
var<private> nodeVar0 : vec3<f32>;
var<private> workingLuminanceCoefficients : vec3<f32>;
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
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec3<f32>;
var<private> nodeVar19 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn58 ( x : f32 ) -> i32 {

	var nodeVar0 : f32;

	nodeVar0 = x;

	return i32( floor( nodeVar0 ) );

}


fn fn75 ( t : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = t;

	return ( ( ( nodeVar0 * nodeVar0 ) * nodeVar0 ) * ( ( nodeVar0 * ( ( nodeVar0 * 6.0 ) - 15.0 ) ) + 10.0 ) );

}


fn fn71 ( x : u32, k : i32 ) -> u32 {

	var nodeVar0 : i32;
	var nodeVar1 : u32;

	nodeVar0 = k;
	nodeVar1 = x;

	return ( ( nodeVar1 << u32( nodeVar0 ) ) | ( nodeVar1 >> u32( ( 32 - nodeVar0 ) ) ) );

}


fn fn73 ( a : u32, b : u32, c : u32 ) -> u32 {

	var nodeVar0 : u32;
	var nodeVar1 : u32;
	var nodeVar2 : u32;

	nodeVar0 = c;
	nodeVar1 = b;
	nodeVar2 = a;
	nodeVar0 = ( nodeVar0 ^ nodeVar1 );
	nodeVar0 = ( nodeVar0 - fn71( nodeVar1, 14 ) );
	nodeVar2 = ( nodeVar2 ^ nodeVar0 );
	nodeVar2 = ( nodeVar2 - fn71( nodeVar0, 11 ) );
	nodeVar1 = ( nodeVar1 ^ nodeVar2 );
	nodeVar1 = ( nodeVar1 - fn71( nodeVar2, 25 ) );
	nodeVar0 = ( nodeVar0 ^ nodeVar1 );
	nodeVar0 = ( nodeVar0 - fn71( nodeVar1, 16 ) );
	nodeVar2 = ( nodeVar2 ^ nodeVar0 );
	nodeVar2 = ( nodeVar2 - fn71( nodeVar0, 4 ) );
	nodeVar1 = ( nodeVar1 ^ nodeVar2 );
	nodeVar1 = ( nodeVar1 - fn71( nodeVar2, 14 ) );
	nodeVar0 = ( nodeVar0 ^ nodeVar1 );
	nodeVar0 = ( nodeVar0 - fn71( nodeVar1, 24 ) );

	return nodeVar0;

}


fn fn78 ( x : i32, y : i32, z : i32 ) -> u32 {

	var nodeVar0 : i32;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : u32;
	var nodeVar4 : u32;
	var nodeVar5 : u32;
	var nodeVar6 : u32;

	nodeVar0 = z;
	nodeVar1 = y;
	nodeVar2 = x;
	nodeVar3 = 3u;
	nodeVar4 = 0u;
	nodeVar5 = 0u;
	nodeVar6 = 0u;
	nodeVar6 = ( ( 3735928559u + ( nodeVar3 << 2u ) ) + 13u );
	nodeVar5 = nodeVar6;
	nodeVar4 = nodeVar5;
	nodeVar4 = ( nodeVar4 + u32( nodeVar2 ) );
	nodeVar5 = ( nodeVar5 + u32( nodeVar1 ) );
	nodeVar6 = ( nodeVar6 + u32( nodeVar0 ) );

	return fn73( nodeVar4, nodeVar5, nodeVar6 );

}


fn fn56 ( b : bool, t : f32, f : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : bool;
	var nodeVar3 : f32;

	nodeVar0 = f;
	nodeVar1 = t;
	nodeVar2 = b;

	return select( nodeVar0, nodeVar1, nodeVar2 );

}


fn fn57 ( val : f32, b : bool ) -> f32 {

	var nodeVar0 : bool;
	var nodeVar1 : f32;
	var nodeVar2 : f32;

	nodeVar0 = b;
	nodeVar1 = val;

	return select( nodeVar1, ( - nodeVar1 ), nodeVar0 );

}


fn fn64 ( hash : u32, x : f32, y : f32, z : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : u32;
	var nodeVar4 : u32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;

	nodeVar0 = z;
	nodeVar1 = y;
	nodeVar2 = x;
	nodeVar3 = hash;
	nodeVar4 = ( nodeVar3 & 15u );
	nodeVar5 = fn56( ( nodeVar4 < 8u ), nodeVar2, nodeVar1 );
	nodeVar6 = fn56( ( nodeVar4 < 4u ), nodeVar1, fn56( ( ( nodeVar4 == 12u ) || ( nodeVar4 == 14u ) ), nodeVar2, nodeVar0 ) );

	return ( fn57( nodeVar5, bool( ( nodeVar4 & 1u ) ) ) + fn57( nodeVar6, bool( ( nodeVar4 & 2u ) ) ) );

}


fn fn61 ( v0 : f32, v1 : f32, v2 : f32, v3 : f32, v4 : f32, v5 : f32, v6 : f32, v7 : f32, s : f32, t : f32, r : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : f32;
	var nodeVar12 : f32;
	var nodeVar13 : f32;

	nodeVar0 = r;
	nodeVar1 = t;
	nodeVar2 = s;
	nodeVar3 = v7;
	nodeVar4 = v6;
	nodeVar5 = v5;
	nodeVar6 = v4;
	nodeVar7 = v3;
	nodeVar8 = v2;
	nodeVar9 = v1;
	nodeVar10 = v0;
	nodeVar11 = ( 1.0 - nodeVar2 );
	nodeVar12 = ( 1.0 - nodeVar1 );
	nodeVar13 = ( 1.0 - nodeVar0 );

	return ( ( nodeVar13 * ( ( nodeVar12 * ( ( nodeVar10 * nodeVar11 ) + ( nodeVar9 * nodeVar2 ) ) ) + ( nodeVar1 * ( ( nodeVar8 * nodeVar11 ) + ( nodeVar7 * nodeVar2 ) ) ) ) ) + ( nodeVar0 * ( ( nodeVar12 * ( ( nodeVar6 * nodeVar11 ) + ( nodeVar5 * nodeVar2 ) ) ) + ( nodeVar1 * ( ( nodeVar4 * nodeVar11 ) + ( nodeVar3 * nodeVar2 ) ) ) ) ) );

}


fn fn68 ( v : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = v;

	return ( 0.982 * nodeVar0 );

}


fn fn84 ( p : vec3<f32> ) -> f32 {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : i32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : f32;
	var nodeVar12 : f32;
	var nodeVar13 : f32;

	nodeVar0 = p;
	nodeVar1 = 0;
	nodeVar2 = 0;
	nodeVar3 = 0;
	nodeVar4 = nodeVar0.x;
	nodeVar1 = fn58( nodeVar4 );
	nodeVar5 = ( nodeVar4 - f32( nodeVar1 ) );
	nodeVar6 = nodeVar0.y;
	nodeVar2 = fn58( nodeVar6 );
	nodeVar7 = ( nodeVar6 - f32( nodeVar2 ) );
	nodeVar8 = nodeVar0.z;
	nodeVar3 = fn58( nodeVar8 );
	nodeVar9 = ( nodeVar8 - f32( nodeVar3 ) );
	nodeVar10 = fn75( nodeVar5 );
	nodeVar11 = fn75( nodeVar7 );
	nodeVar12 = fn75( nodeVar9 );
	nodeVar13 = fn61( fn64( fn78( nodeVar1, nodeVar2, nodeVar3 ), nodeVar5, nodeVar7, nodeVar9 ), fn64( fn78( ( nodeVar1 + 1 ), nodeVar2, nodeVar3 ), ( nodeVar5 - 1.0 ), nodeVar7, nodeVar9 ), fn64( fn78( nodeVar1, ( nodeVar2 + 1 ), nodeVar3 ), nodeVar5, ( nodeVar7 - 1.0 ), nodeVar9 ), fn64( fn78( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ), nodeVar3 ), ( nodeVar5 - 1.0 ), ( nodeVar7 - 1.0 ), nodeVar9 ), fn64( fn78( nodeVar1, nodeVar2, ( nodeVar3 + 1 ) ), nodeVar5, nodeVar7, ( nodeVar9 - 1.0 ) ), fn64( fn78( ( nodeVar1 + 1 ), nodeVar2, ( nodeVar3 + 1 ) ), ( nodeVar5 - 1.0 ), nodeVar7, ( nodeVar9 - 1.0 ) ), fn64( fn78( nodeVar1, ( nodeVar2 + 1 ), ( nodeVar3 + 1 ) ), nodeVar5, ( nodeVar7 - 1.0 ), ( nodeVar9 - 1.0 ) ), fn64( fn78( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ), ( nodeVar3 + 1 ) ), ( nodeVar5 - 1.0 ), ( nodeVar7 - 1.0 ), ( nodeVar9 - 1.0 ) ), nodeVar10, nodeVar11, nodeVar12 );

	return fn68( nodeVar13 );

}


fn fn42 ( color : vec3<f32>, adjustment : f32, luminanceCoefficients : vec3<f32> ) -> vec3<f32> {

	


	return max( mix( vec3<f32>( dot( color, luminanceCoefficients ) ), color, adjustment ), vec3<f32>( 0.0 ) );

}


fn fn44 ( color : vec3<f32>, adjustment : f32 ) -> vec3<f32> {

	

	let nodeConst0 = cos( adjustment );

	return max( ( ( color * vec3<f32>( nodeConst0 ) ) + ( ( cross( vec3<f32>( 0.57735, 0.57735, 0.57735 ), color ) * vec3<f32>( sin( adjustment ) ) ) + ( vec3<f32>( 0.57735, 0.57735, 0.57735 ) * vec3<f32>( ( dot( vec3<f32>( 0.57735, 0.57735, 0.57735 ), color ) * ( 1.0 - nodeConst0 ) ) ) ) ) ), vec3<f32>( 0.0 ) );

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


fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn35 ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) positionLocal : vec3<f32>,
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
	nodeVar0 = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst1 = ( positionLocal * vec3<f32>( 0.5 ) );
	let nodeConst2 = vec3<f32>( 0.0, ( - render.nodeUniform7 ), 0.0 );
	let nodeConst3 = ( ( ( ( fn84( ( nodeConst1 + nodeConst2 ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 );
	let nodeConst4 = ( clamp( pow( ( ( ( nodeConst3 * 0.5 ) + ( ( ( ( ( fn84( ( ( ( nodeConst1 * vec3<f32>( 2.0 ) ) - ( nodeConst2 * vec3<f32>( 1.5 ) ) ) + vec3<f32>( ( nodeConst3 * 0.4 ) ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * 0.35 ) ) + ( ( ( ( ( fn84( ( ( nodeConst1 * vec3<f32>( 4.0 ) ) + ( nodeConst2 * vec3<f32>( 2.5 ) ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * 0.15 ) ), 2.5 ), 0.0, 1.0 ) + 0.1 );
	nodeVar0 = mix( vec3<f32>( 0.0, 0.0, 0.0 ), render.nodeUniform6, smoothstep( 0.05, 0.35, nodeConst4 ) );
	nodeVar0 = mix( nodeVar0, render.nodeUniform8, smoothstep( 0.35, 0.65, nodeConst4 ) );
	nodeVar0 = mix( nodeVar0, render.nodeUniform9, smoothstep( 0.65, 1.0, nodeConst4 ) );
	workingLuminanceCoefficients = vec3<f32>( 0.2126, 0.7152, 0.0722 );
	EmissiveColor = ( ( ( ( ( ( fn44( fn42( nodeVar0, render.nodeUniform10, workingLuminanceCoefficients ), render.nodeUniform11 ) * vec3<f32>( pow( max( ( render.nodeUniform12 / 8.34 ), 0.0 ), 4.0 ) ) ) * vec3<f32>( max( ( render.nodeUniform13 / 11.02 ), 0.0 ) ) ) * vec3<f32>( render.nodeUniform14 ) ) * vec3<f32>( render.nodeUniform15 ) ) * vec3<f32>( smoothstep( 0.0, 3.0, render.nodeUniform7 ) ) ) * vec3<f32>( object.nodeUniform16 ) );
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
	let nodeConst5 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar1 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, nodeConst5, 0.0 ).xy;
	let dfg = nodeVar1;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst6 = ( render.nodeUniform19 - v_positionView );
	let nodeConst7 = normalize( nodeConst6 );

	if ( ( 0.0 == 1.0 ) ) {

		nodeVar3 = vec3<f32>( 0.0, 0.0, 0.0 );
		let nodeConst8 = clamp( ( ( ( ( render.nodeUniform12 / 8.34 ) * 0.5 ) + 0.2 ) + render.nodeUniform20 ), 0.0, 1.0 );
		nodeVar3 = mix( vec3<f32>( 0.0, 0.0, 0.0 ), render.nodeUniform6, smoothstep( 0.05, 0.35, nodeConst8 ) );
		nodeVar3 = mix( nodeVar3, render.nodeUniform8, smoothstep( 0.35, 0.65, nodeConst8 ) );
		nodeVar3 = mix( nodeVar3, render.nodeUniform9, smoothstep( 0.65, 1.0, nodeConst8 ) );
		nodeVar2 = fn44( fn42( nodeVar3, render.nodeUniform10, workingLuminanceCoefficients ), render.nodeUniform11 );

	} else {

		nodeVar4 = vec3<f32>( 0.0, 0.0, 0.0 );
		let nodeConst9 = vec3<f32>( 0.0, render.nodeUniform23, 0.0 );
		let nodeConst10 = length( ( v_positionWorld - ( ( render.nodeUniform21 + render.nodeUniform22 ) + ( nodeConst9 * vec3<f32>( clamp( ( dot( ( v_positionWorld - render.nodeUniform21 ), nodeConst9 ) / dot( nodeConst9, nodeConst9 ) ), 0.0, 1.0 ) ) ) ) ) );
		let nodeConst11 = ( v_positionWorld.xz - render.nodeUniform21.xz );
		let nodeConst12 = atan2( nodeConst11.y, nodeConst11.x );
		let nodeConst13 = clamp( ( clamp( ( 1.0 - ( nodeConst10 / render.nodeUniform24 ) ), 0.0, 1.0 ) * mix( ( ( ( ( ( ( ( fn84( vec3<f32>( ( v_positionWorld.x * ( 0.6 * render.nodeUniform25 ) ), ( render.nodeUniform7 * 1.2 ), ( v_positionWorld.z * ( 0.6 * render.nodeUniform25 ) ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * 0.65 ) + ( ( ( ( ( fn84( vec3<f32>( ( v_positionWorld.x * ( 1.5 * render.nodeUniform25 ) ), ( render.nodeUniform7 * 2.5 ), ( v_positionWorld.z * ( 1.5 * render.nodeUniform25 ) ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * 0.35 ) ) * ( ( mix( 1.0, ( ( ( ( fn84( vec3<f32>( ( cos( nodeConst12 ) * ( 1.5 * render.nodeUniform25 ) ), ( sin( nodeConst12 ) * ( 1.5 * render.nodeUniform25 ) ), ( render.nodeUniform7 * 0.6 ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ), smoothstep( 0.0, render.nodeUniform26, length( nodeConst11 ) ) ) * 0.5 ) + 0.5 ) ), 1.0, clamp( ( nodeConst10 / render.nodeUniform27 ), 0.0, 1.0 ) ) ), 0.0, 1.0 );
		nodeVar4 = mix( vec3<f32>( 0.0, 0.0, 0.0 ), render.nodeUniform6, smoothstep( 0.05, 0.35, nodeConst13 ) );
		nodeVar4 = mix( nodeVar4, render.nodeUniform8, smoothstep( 0.35, 0.65, nodeConst13 ) );
		nodeVar4 = mix( nodeVar4, render.nodeUniform9, smoothstep( 0.65, 1.0, nodeConst13 ) );
		nodeVar2 = fn44( fn42( nodeVar4, render.nodeUniform10, workingLuminanceCoefficients ), render.nodeUniform11 );

	}


	if ( ( 0.0 == 1.0 ) ) {

		nodeVar5 = render.nodeUniform28;

	} else {

		nodeVar5 = render.nodeUniform29;

	}


	if ( ( 0.0 == 1.0 ) ) {

		let nodeConst9 = vec3<f32>( 0.0, render.nodeUniform23, 0.0 );
		let nodeConst10 = length( ( v_positionWorld - ( ( render.nodeUniform21 + render.nodeUniform22 ) + ( nodeConst9 * vec3<f32>( clamp( ( dot( ( v_positionWorld - render.nodeUniform21 ), nodeConst9 ) / dot( nodeConst9, nodeConst9 ) ), 0.0, 1.0 ) ) ) ) ) );
		nodeVar6 = ( ( 1.0 / ( pow( nodeConst10, 2.0 ) + pow( 1.2, 2.0 ) ) ) / ( 1.0 / max( pow( length( ( v_positionWorld - render.nodeUniform21 ) ), 2.0 ), 0.01 ) ) );

	} else {

		nodeVar6 = 1.0;

	}


	if ( ( 0.0 == 1.0 ) ) {

		let nodeConst9 = vec3<f32>( 0.0, render.nodeUniform23, 0.0 );
		let nodeConst10 = length( ( v_positionWorld - ( ( render.nodeUniform21 + render.nodeUniform22 ) + ( nodeConst9 * vec3<f32>( clamp( ( dot( ( v_positionWorld - render.nodeUniform21 ), nodeConst9 ) / dot( nodeConst9, nodeConst9 ) ), 0.0, 1.0 ) ) ) ) ) );
		nodeVar7 = mix( render.nodeUniform30, render.nodeUniform31, smoothstep( 0.0, 1.0, clamp( ( nodeConst10 / render.nodeUniform32 ), 0.0, 1.0 ) ) );

	} else {

		nodeVar7 = 1.0;

	}

	nodeVar8 = ( vec3<f32>( clamp( dot( normalView, nodeConst7 ), 0.0, 1.0 ) ) * ( ( ( ( ( ( ( ( ( nodeVar2 * vec3<f32>( pow( max( ( render.nodeUniform12 / 8.34 ), 0.0 ), 4.0 ) ) ) * vec3<f32>( max( ( render.nodeUniform13 / 11.02 ), 0.0 ) ) ) * vec3<f32>( render.nodeUniform14 ) ) * vec3<f32>( nodeVar5 ) ) * vec3<f32>( render.nodeUniform15 ) ) * vec3<f32>( smoothstep( 0.0, 3.0, render.nodeUniform7 ) ) ) * vec3<f32>( nodeVar6 ) ) * vec3<f32>( nodeVar7 ) ) * vec3<f32>( fn54( length( nodeConst6 ), render.nodeUniform33, render.nodeUniform34 ) ) ) );
	let nodeConst14 = clamp( dot( positionViewDirection, normalize( ( nodeConst7 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst15 = exp2( ( ( ( nodeConst14 * -5.55473 ) - 6.98316 ) * nodeConst14 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar8 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst15 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst15 ) ) ) ) ) );
	let nodeConst16 = normalize( ( nodeConst7 + positionViewDirection ) );
	let nodeConst17 = clamp( dot( positionViewDirection, nodeConst16 ), 0.0, 1.0 );
	let nodeConst18 = exp2( ( ( ( nodeConst17 * -5.55473 ) - 6.98316 ) * nodeConst17 ) );
	let nodeConst19 = max( Roughness, 0.045 );
	let nodeConst20 = ( nodeConst19 * nodeConst19 );
	directSpecular = ( directSpecular + ( ( nodeVar8 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst18 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst18 ) ) ) * vec3<f32>( fn120( nodeConst20, clamp( dot( normalView, nodeConst7 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst20, clamp( dot( normalView, nodeConst16 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	let nodeConst21 = ( render.nodeUniform35 - v_positionView );
	let nodeConst22 = normalize( nodeConst21 );
	shadowPositionWorld = v_positionWorld;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst23 = ( render.nodeUniform38 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform40 ) ) ), 1.0 ) );
	let nodeConst24 = ( nodeConst23.xyz / vec3<f32>( nodeConst23.w ) );
	let nodeConst25 = vec3<f32>( nodeConst24.x, ( 1.0 - nodeConst24.y ), ( nodeConst24.z + render.nodeUniform41 ) );
	nodeVar9 = textureSample( nodeUniform37, nodeUniform37_sampler, nodeConst25.xy );

	if ( ( ( ( ( ( nodeConst25.x >= 0.0 ) && ( nodeConst25.x <= 1.0 ) ) && ( nodeConst25.y >= 0.0 ) ) && ( nodeConst25.y <= 1.0 ) ) && ( nodeConst25.z <= 1.0 ) ) ) {

		let nodeConst26 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst27 = ( vec2<f32>( render.nodeUniform43 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform44 ) );
		let nodeConst28 = ( nodeConst25.xy + ( fn35( 0, 5, nodeConst26 ) * nodeConst27 ) );
		nodeVar11 = textureSampleCompare( nodeUniform42, nodeUniform42_sampler, nodeConst28, nodeConst25.z );
		let nodeConst29 = ( nodeConst25.xy + ( fn35( 1, 5, nodeConst26 ) * nodeConst27 ) );
		nodeVar12 = textureSampleCompare( nodeUniform42, nodeUniform42_sampler, nodeConst29, nodeConst25.z );
		let nodeConst30 = ( nodeConst25.xy + ( fn35( 2, 5, nodeConst26 ) * nodeConst27 ) );
		nodeVar13 = textureSampleCompare( nodeUniform42, nodeUniform42_sampler, nodeConst30, nodeConst25.z );
		let nodeConst31 = ( nodeConst25.xy + ( fn35( 3, 5, nodeConst26 ) * nodeConst27 ) );
		nodeVar14 = textureSampleCompare( nodeUniform42, nodeUniform42_sampler, nodeConst31, nodeConst25.z );
		let nodeConst32 = ( nodeConst25.xy + ( fn35( 4, 5, nodeConst26 ) * nodeConst27 ) );
		nodeVar15 = textureSampleCompare( nodeUniform42, nodeUniform42_sampler, nodeConst32, nodeConst25.z );
		nodeVar10 = ( ( ( ( ( nodeVar11 + nodeVar12 ) + nodeVar13 ) + nodeVar14 ) + nodeVar15 ) * 0.2 );

	} else {

		nodeVar10 = 1.0;

	}

	nodeVar16 = mix( vec4<f32>( 1.0 ), mix( nodeVar9, vec4<f32>( 1.0 ), vec4<f32>( nodeVar10 ) ), ( render.nodeUniform45 * nodeVar9.w ) );
	nodeVar17 = ( vec4<f32>( clamp( dot( normalView, nodeConst22 ), 0.0, 1.0 ) ) * ( ( ( vec4<f32>( render.nodeUniform36, 1.0 ) * nodeVar16 ) * vec4<f32>( smoothstep( render.nodeUniform46, render.nodeUniform47, dot( nodeConst22, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform48 - render.nodeUniform49 ), 0.0 ) ).xyz ) ) ) ) ) * vec4<f32>( fn54( length( nodeConst21 ), render.nodeUniform50, render.nodeUniform51 ) ) ) );
	let nodeConst33 = clamp( dot( positionViewDirection, normalize( ( nodeConst22 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst34 = exp2( ( ( ( nodeConst33 * -5.55473 ) - 6.98316 ) * nodeConst33 ) );
	directDiffuse = ( vec4<f32>( directDiffuse, 1.0 ) + ( ( nodeVar17 * vec4<f32>( ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ), 1.0 ) ) * vec4<f32>( ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst34 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst34 ) ) ) ), 1.0 ) ) ).xyz;
	let nodeConst35 = normalize( ( nodeConst22 + positionViewDirection ) );
	let nodeConst36 = clamp( dot( positionViewDirection, nodeConst35 ), 0.0, 1.0 );
	let nodeConst37 = exp2( ( ( ( nodeConst36 * -5.55473 ) - 6.98316 ) * nodeConst36 ) );
	let nodeConst38 = max( Roughness, 0.045 );
	let nodeConst39 = ( nodeConst38 * nodeConst38 );
	directSpecular = ( vec4<f32>( directSpecular, 1.0 ) + ( ( nodeVar17 * vec4<f32>( ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst37 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst37 ) ) ) * vec3<f32>( fn120( nodeConst39, clamp( dot( normalView, nodeConst22 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst39, clamp( dot( normalView, nodeConst35 ), 0.0, 1.0 ) ) ) ), 1.0 ) ) * vec4<f32>( multiScatteringCompensation, 1.0 ) ) ).xyz;
	nodeVar18 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar18 );
	nodeVar19 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar19 );
	let nodeConst40 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst40 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst40 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst40 ) ), vec3<f32>( nodeConst40 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
