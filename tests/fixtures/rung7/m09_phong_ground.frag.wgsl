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
@binding( 1 ) @group( 1 ) var nodeUniform15_sampler : sampler_comparison;
@binding( 2 ) @group( 1 ) var nodeUniform15 : texture_depth_2d;
@binding( 3 ) @group( 1 ) var nodeUniform31_sampler : sampler_comparison;
@binding( 4 ) @group( 1 ) var nodeUniform31 : texture_depth_2d;

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : f32,
	nodeUniform8 : mat3x3<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform23 : f32,
	nodeUniform24 : f32,
	nodeUniform10 : vec3<f32>,
	nodeUniform27 : vec3<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform22 : vec3<f32>,
	nodeUniform25 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform9 : vec3<f32>,
	nodeUniform35 : vec3<f32>,
	nodeUniform36 : f32,
	nodeUniform37 : f32,
	nodeUniform11 : mat4x4<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : vec2<f32>,
	nodeUniform18 : f32,
	nodeUniform28 : mat4x4<f32>,
	nodeUniform29 : f32,
	nodeUniform30 : f32,
	nodeUniform32 : f32,
	nodeUniform33 : vec2<f32>,
	nodeUniform34 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Shininess : f32;
var<private> SpecularColor : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> irradiance : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : f32;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> directSpecular : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> indirectDiffuse : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> nodeVar16 : vec4<f32>;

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


fn fn82 ( x : i32, y : i32, z : i32 ) -> vec3<u32> {

	var nodeVar0 : i32;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : u32;
	var nodeVar4 : vec3<u32>;

	nodeVar0 = z;
	nodeVar1 = y;
	nodeVar2 = x;
	nodeVar3 = fn78( nodeVar2, nodeVar1, nodeVar0 );
	nodeVar4 = vec3<u32>( 0u, 0u, 0u );
	nodeVar4.x = ( nodeVar3 & 255u );
	nodeVar4.y = ( ( nodeVar3 >> 8u ) & 255u );
	nodeVar4.z = ( ( nodeVar3 >> 16u ) & 255u );

	return nodeVar4;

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


fn fn66 ( hash : vec3<u32>, x : f32, y : f32, z : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : vec3<u32>;

	nodeVar0 = z;
	nodeVar1 = y;
	nodeVar2 = x;
	nodeVar3 = hash;

	return vec3<f32>( fn64( nodeVar3.x, nodeVar2, nodeVar1, nodeVar0 ), fn64( nodeVar3.y, nodeVar2, nodeVar1, nodeVar0 ), fn64( nodeVar3.z, nodeVar2, nodeVar1, nodeVar0 ) );

}


fn fn62 ( v0 : vec3<f32>, v1 : vec3<f32>, v2 : vec3<f32>, v3 : vec3<f32>, v4 : vec3<f32>, v5 : vec3<f32>, v6 : vec3<f32>, v7 : vec3<f32>, s : f32, t : f32, r : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : vec3<f32>;
	var nodeVar4 : vec3<f32>;
	var nodeVar5 : vec3<f32>;
	var nodeVar6 : vec3<f32>;
	var nodeVar7 : vec3<f32>;
	var nodeVar8 : vec3<f32>;
	var nodeVar9 : vec3<f32>;
	var nodeVar10 : vec3<f32>;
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

	return ( ( vec3<f32>( nodeVar13 ) * ( ( vec3<f32>( nodeVar12 ) * ( ( nodeVar10 * vec3<f32>( nodeVar11 ) ) + ( nodeVar9 * vec3<f32>( nodeVar2 ) ) ) ) + ( vec3<f32>( nodeVar1 ) * ( ( nodeVar8 * vec3<f32>( nodeVar11 ) ) + ( nodeVar7 * vec3<f32>( nodeVar2 ) ) ) ) ) ) + ( vec3<f32>( nodeVar0 ) * ( ( vec3<f32>( nodeVar12 ) * ( ( nodeVar6 * vec3<f32>( nodeVar11 ) ) + ( nodeVar5 * vec3<f32>( nodeVar2 ) ) ) ) + ( vec3<f32>( nodeVar1 ) * ( ( nodeVar4 * vec3<f32>( nodeVar11 ) ) + ( nodeVar3 * vec3<f32>( nodeVar2 ) ) ) ) ) ) );

}


fn fn70 ( v : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = v;

	return ( vec3<f32>( 0.982 ) * nodeVar0 );

}


fn fn86 ( p : vec3<f32> ) -> vec3<f32> {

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
	var nodeVar13 : vec3<f32>;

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
	nodeVar13 = fn62( fn66( fn82( nodeVar1, nodeVar2, nodeVar3 ), nodeVar5, nodeVar7, nodeVar9 ), fn66( fn82( ( nodeVar1 + 1 ), nodeVar2, nodeVar3 ), ( nodeVar5 - 1.0 ), nodeVar7, nodeVar9 ), fn66( fn82( nodeVar1, ( nodeVar2 + 1 ), nodeVar3 ), nodeVar5, ( nodeVar7 - 1.0 ), nodeVar9 ), fn66( fn82( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ), nodeVar3 ), ( nodeVar5 - 1.0 ), ( nodeVar7 - 1.0 ), nodeVar9 ), fn66( fn82( nodeVar1, nodeVar2, ( nodeVar3 + 1 ) ), nodeVar5, nodeVar7, ( nodeVar9 - 1.0 ) ), fn66( fn82( ( nodeVar1 + 1 ), nodeVar2, ( nodeVar3 + 1 ) ), ( nodeVar5 - 1.0 ), nodeVar7, ( nodeVar9 - 1.0 ) ), fn66( fn82( nodeVar1, ( nodeVar2 + 1 ), ( nodeVar3 + 1 ) ), nodeVar5, ( nodeVar7 - 1.0 ), ( nodeVar9 - 1.0 ) ), fn66( fn82( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ), ( nodeVar3 + 1 ) ), ( nodeVar5 - 1.0 ), ( nodeVar7 - 1.0 ), ( nodeVar9 - 1.0 ) ), nodeVar10, nodeVar11, nodeVar12 );

	return fn70( nodeVar13 );

}


fn fn98 ( p : vec3<f32>, octaves : i32, lacunarity : f32, diminish : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : i32;
	var nodeVar3 : vec3<f32>;
	var nodeVar4 : vec3<f32>;
	var nodeVar5 : f32;

	nodeVar0 = diminish;
	nodeVar1 = lacunarity;
	nodeVar2 = octaves;
	nodeVar3 = p;
	nodeVar4 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar5 = 1.0;

	for ( var i : i32 = 0; i < nodeVar2; i ++ ) {

		nodeVar4 = ( nodeVar4 + ( vec3<f32>( nodeVar5 ) * fn86( nodeVar3 ) ) );
		nodeVar5 = ( nodeVar5 * nodeVar0 );
		nodeVar3 = ( nodeVar3 * vec3<f32>( nodeVar1 ) );

	}


	return nodeVar4;

}


fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn35 ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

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




@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@location( 3 ) v_positionViewDirection : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( ( ( clamp( ( fn98( ( v_positionWorld * vec3<f32>( 2.0 ) ), 3, 2.0, 0.5 ) * vec3<f32>( 1.0 ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) ).zzz * vec3<f32>( 0.2 ) ) + vec3<f32>( 0.5 ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	Shininess = max( object.nodeUniform2, 0.0001 );
	SpecularColor = object.nodeUniform3;
	EmissiveColor = ( object.nodeUniform4 * vec3<f32>( object.nodeUniform5 ) );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = ( irradiance + render.nodeUniform6 );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	let nodeConst0 = ( render.nodeUniform9 - v_positionView );
	let nodeConst1 = normalize( nodeConst0 );
	nodeVar0 = v_positionWorld;
	nodeVar1 = ( nodeVar0.xz + clamp( ( fn98( ( v_positionWorld * vec3<f32>( 2.0 ) ), 3, 2.0, 0.5 ) * vec3<f32>( 1.0 ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) ).xz );
	nodeVar0.x = nodeVar1[ 0 ];
	nodeVar0.z = nodeVar1[ 1 ];
	shadowPositionWorld = nodeVar0;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst2 = ( render.nodeUniform11 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform13 ) ) ), 1.0 ) );
	let nodeConst3 = ( nodeConst2.xyz / vec3<f32>( nodeConst2.w ) );
	let nodeConst4 = vec3<f32>( nodeConst3.x, ( 1.0 - nodeConst3.y ), ( nodeConst3.z + render.nodeUniform14 ) );

	if ( ( ( ( ( ( nodeConst4.x >= 0.0 ) && ( nodeConst4.x <= 1.0 ) ) && ( nodeConst4.y >= 0.0 ) ) && ( nodeConst4.y <= 1.0 ) ) && ( nodeConst4.z <= 1.0 ) ) ) {

		let nodeConst5 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst6 = ( vec2<f32>( render.nodeUniform16 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform17 ) );
		let nodeConst7 = ( nodeConst4.xy + ( fn35( 0, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar3 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst7, nodeConst4.z );
		let nodeConst8 = ( nodeConst4.xy + ( fn35( 1, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar4 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst8, nodeConst4.z );
		let nodeConst9 = ( nodeConst4.xy + ( fn35( 2, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar5 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst9, nodeConst4.z );
		let nodeConst10 = ( nodeConst4.xy + ( fn35( 3, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar6 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst10, nodeConst4.z );
		let nodeConst11 = ( nodeConst4.xy + ( fn35( 4, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar7 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst11, nodeConst4.z );
		nodeVar2 = ( ( ( ( ( nodeVar3 + nodeVar4 ) + nodeVar5 ) + nodeVar6 ) + nodeVar7 ) * 0.2 );

	} else {

		nodeVar2 = 1.0;

	}

	nodeVar8 = mix( 1.0, nodeVar2, render.nodeUniform18 );
	let nodeConst12 = ( vec3<f32>( clamp( dot( normalView, nodeConst1 ), 0.0, 1.0 ) ) * ( ( ( render.nodeUniform10 * vec3<f32>( nodeVar8 ) ) * vec3<f32>( smoothstep( render.nodeUniform19, render.nodeUniform20, dot( nodeConst1, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform21 - render.nodeUniform22 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( fn54( length( nodeConst0 ), render.nodeUniform23, render.nodeUniform24 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst12 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst13 = normalize( ( nodeConst1 + positionViewDirection ) );
	let nodeConst14 = clamp( dot( positionViewDirection, nodeConst13 ), 0.0, 1.0 );
	let nodeConst15 = exp2( ( ( ( nodeConst14 * -5.55473 ) - 6.98316 ) * nodeConst14 ) );
	directSpecular = ( directSpecular + ( ( nodeConst12 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst15 ) ) ) + vec3<f32>( ( 1.0 * nodeConst15 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst13 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	let nodeConst16 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform25 - render.nodeUniform26 ), 0.0 ) ).xyz );
	shadowPositionWorld = nodeVar0;
	let nodeConst17 = ( render.nodeUniform28 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform29 ) ) ), 1.0 ) );
	let nodeConst18 = ( nodeConst17.xyz / vec3<f32>( nodeConst17.w ) );
	let nodeConst19 = vec3<f32>( nodeConst18.x, ( 1.0 - nodeConst18.y ), ( nodeConst18.z + render.nodeUniform30 ) );

	if ( ( ( ( ( ( nodeConst19.x >= 0.0 ) && ( nodeConst19.x <= 1.0 ) ) && ( nodeConst19.y >= 0.0 ) ) && ( nodeConst19.y <= 1.0 ) ) && ( nodeConst19.z <= 1.0 ) ) ) {

		let nodeConst20 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst21 = ( vec2<f32>( render.nodeUniform32 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform33 ) );
		let nodeConst22 = ( nodeConst19.xy + ( fn35( 0, 5, nodeConst20 ) * nodeConst21 ) );
		nodeVar10 = textureSampleCompare( nodeUniform31, nodeUniform31_sampler, nodeConst22, nodeConst19.z );
		let nodeConst23 = ( nodeConst19.xy + ( fn35( 1, 5, nodeConst20 ) * nodeConst21 ) );
		nodeVar11 = textureSampleCompare( nodeUniform31, nodeUniform31_sampler, nodeConst23, nodeConst19.z );
		let nodeConst24 = ( nodeConst19.xy + ( fn35( 2, 5, nodeConst20 ) * nodeConst21 ) );
		nodeVar12 = textureSampleCompare( nodeUniform31, nodeUniform31_sampler, nodeConst24, nodeConst19.z );
		let nodeConst25 = ( nodeConst19.xy + ( fn35( 3, 5, nodeConst20 ) * nodeConst21 ) );
		nodeVar13 = textureSampleCompare( nodeUniform31, nodeUniform31_sampler, nodeConst25, nodeConst19.z );
		let nodeConst26 = ( nodeConst19.xy + ( fn35( 4, 5, nodeConst20 ) * nodeConst21 ) );
		nodeVar14 = textureSampleCompare( nodeUniform31, nodeUniform31_sampler, nodeConst26, nodeConst19.z );
		nodeVar9 = ( ( ( ( ( nodeVar10 + nodeVar11 ) + nodeVar12 ) + nodeVar13 ) + nodeVar14 ) * 0.2 );

	} else {

		nodeVar9 = 1.0;

	}

	nodeVar15 = mix( 1.0, nodeVar9, render.nodeUniform34 );
	let nodeConst27 = ( vec3<f32>( clamp( dot( normalView, nodeConst16 ), 0.0, 1.0 ) ) * ( render.nodeUniform27 * vec3<f32>( nodeVar15 ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst27 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	let nodeConst28 = normalize( ( nodeConst16 + positionViewDirection ) );
	let nodeConst29 = clamp( dot( positionViewDirection, nodeConst28 ), 0.0, 1.0 );
	let nodeConst30 = exp2( ( ( ( nodeConst29 * -5.55473 ) - 6.98316 ) * nodeConst29 ) );
	directSpecular = ( directSpecular + ( ( nodeConst27 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst30 ) ) ) + vec3<f32>( ( 1.0 * nodeConst30 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst28 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	Output = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	nodeVar16 = vec4<f32>( mix( Output.xyz, render.nodeUniform35, smoothstep( render.nodeUniform36, render.nodeUniform37, ( - v_positionView.z ) ) ), Output.w );
	let nodeConst31 = nodeVar16;
	Output = nodeConst31;

	// result

	output.color = nodeConst31;

	return output;

}
