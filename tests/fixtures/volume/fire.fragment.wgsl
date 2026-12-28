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
@binding( 1 ) @group( 1 ) var nodeUniform37_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform37 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform43_sampler : sampler_comparison;
@binding( 4 ) @group( 1 ) var nodeUniform43 : texture_depth_2d;
@binding( 5 ) @group( 1 ) var nodeUniform53_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform53 : texture_3d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform54_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform54 : texture_3d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : i32,
	nodeUniform40 : mat3x3<f32>,
	nodeUniform52 : vec3<f32>,
	nodeUniform55 : vec3<f32>,
	nodeUniform56 : f32,
	nodeUniform57 : f32,
	nodeUniform58 : f32,
	nodeUniform59 : f32,
	nodeUniform60 : f32,
	nodeUniform61 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform8 : u32,
	nodeUniform21 : f32,
	nodeUniform24 : f32,
	nodeUniform10 : f32,
	nodeUniform16 : vec3<f32>,
	nodeUniform25 : f32,
	nodeUniform13 : vec3<f32>,
	nodeUniform12 : vec3<f32>,
	nodeUniform9 : vec3<f32>,
	nodeUniform15 : f32,
	nodeUniform26 : f32,
	nodeUniform27 : f32,
	nodeUniform29 : f32,
	nodeUniform30 : f32,
	nodeUniform31 : f32,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform23 : f32,
	nodeUniform22 : f32,
	nodeUniform18 : f32,
	nodeUniform17 : vec3<f32>,
	nodeUniform28 : f32,
	nodeUniform11 : f32,
	nodeUniform14 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform34 : f32,
	nodeUniform35 : f32,
	nodeUniform45 : f32,
	nodeUniform46 : f32,
	nodeUniform50 : f32,
	nodeUniform51 : f32,
	nodeUniform36 : vec3<f32>,
	nodeUniform48 : vec3<f32>,
	nodeUniform49 : vec3<f32>,
	nodeUniform32 : vec3<f32>,
	nodeUniform47 : vec3<f32>,
	nodeUniform38 : mat4x4<f32>,
	nodeUniform41 : f32,
	nodeUniform42 : f32,
	nodeUniform44 : f32,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> workingLuminanceCoefficients : vec3<f32>;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec3<f32>;
var<private> nodeVar22 : vec3<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec3<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec3<f32>;
var<private> nodeVar30 : vec3<f32>;
var<private> nodeVar31 : vec3<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : vec3<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : vec3<f32>;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : vec3<f32>;
var<private> nodeVar38 : vec3<f32>;
var<private> nodeVar39 : vec3<f32>;
var<private> nodeVar40 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn42 ( color : vec3<f32>, adjustment : f32, luminanceCoefficients : vec3<f32> ) -> vec3<f32> {

	


	return max( mix( vec3<f32>( dot( color, luminanceCoefficients ) ), color, adjustment ), vec3<f32>( 0.0 ) );

}


fn fn44 ( color : vec3<f32>, adjustment : f32 ) -> vec3<f32> {

	

	let nodeConst0 = cos( adjustment );

	return max( ( ( color * vec3<f32>( nodeConst0 ) ) + ( ( cross( vec3<f32>( 0.57735, 0.57735, 0.57735 ), color ) * vec3<f32>( sin( adjustment ) ) ) + ( vec3<f32>( 0.57735, 0.57735, 0.57735 ) * vec3<f32>( ( dot( vec3<f32>( 0.57735, 0.57735, 0.57735 ), color ) * ( 1.0 - nodeConst0 ) ) ) ) ) ), vec3<f32>( 0.0 ) );

}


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


fn tsl_mod_vec4( x : vec4f, y : vec4f ) -> vec4f { return x - y * floor( x / y ); }
fn fn142 ( x : vec4<f32> ) -> vec4<f32> {

	


	return tsl_mod_vec4( ( ( ( x * x ) * vec4<f32>( 34.0 ) ) + x ), vec4<f32>( 289.0 ) );

}


fn tsl_mod_vec3( x : vec3f, y : vec3f ) -> vec3f { return x - y * floor( x / y ); }
fn fn143 ( v : vec3<f32> ) -> f32 {

	

	let nodeConst0 = ( vec2<f32>( 1.0 ) / vec2<f32>( 6.0, 3.0 ) );
	var nodeVar0 : vec3<f32> = floor( ( v + vec3<f32>( dot( v, vec3<f32>( nodeConst0, 0.0 ).yyy ) ) ) );
	nodeVar0 = tsl_mod_vec3( nodeVar0, vec3<f32>( 289.0 ) );
	let nodeConst1 = ( ( v - nodeVar0 ) + vec3<f32>( dot( nodeVar0, vec3<f32>( nodeConst0, 0.0 ).xxx ) ) );
	let nodeConst2 = step( nodeConst1.yzx, nodeConst1 );
	let nodeConst3 = min( nodeConst2, ( vec3<f32>( 1.0 ) - nodeConst2 ).zxy );
	let nodeConst4 = max( nodeConst2, ( vec3<f32>( 1.0 ) - nodeConst2 ).zxy );
	let nodeConst5 = fn142( ( ( fn142( ( ( fn142( ( vec4<f32>( nodeVar0.z ) + vec4<f32>( 0.0, nodeConst3.z, nodeConst4.z, 1.0 ) ) ) + vec4<f32>( nodeVar0.y ) ) + vec4<f32>( 0.0, nodeConst3.y, nodeConst4.y, 1.0 ) ) ) + vec4<f32>( nodeVar0.x ) ) + vec4<f32>( 0.0, nodeConst3.x, nodeConst4.x, 1.0 ) ) );
	let nodeConst6 = ( ( vec3<f32>( 0.142857142857 ) * vec4<f32>( 0.0, 0.5, 1.0, 2.0 ).wyz ) - vec4<f32>( 0.0, 0.5, 1.0, 2.0 ).xzx );
	let nodeConst7 = ( nodeConst5 - ( vec4<f32>( 49.0 ) * floor( ( ( nodeConst5 * vec4<f32>( nodeConst6.z ) ) * vec4<f32>( nodeConst6.z ) ) ) ) );
	let nodeConst8 = floor( ( nodeConst7 * vec4<f32>( nodeConst6.z ) ) );
	let nodeConst9 = ( ( nodeConst8 * vec4<f32>( nodeConst6.x ) ) + vec4<f32>( nodeConst6, 1.0 ).yyyy );
	let nodeConst10 = ( ( floor( ( nodeConst7 - ( vec4<f32>( 7.0 ) * nodeConst8 ) ) ) * vec4<f32>( nodeConst6.x ) ) + vec4<f32>( nodeConst6, 1.0 ).yyyy );
	let nodeConst11 = vec4<f32>( nodeConst9.xy, nodeConst10.xy );
	let nodeConst12 = ( ( vec4<f32>( 1.0 ) - abs( nodeConst9 ) ) - abs( nodeConst10 ) );
	let nodeConst13 = ( - step( nodeConst12, vec4<f32>( 0.0, 0.0, 0.0, 0.0 ) ) );
	let nodeConst14 = ( nodeConst11.xzyw + ( ( ( floor( nodeConst11 ) * vec4<f32>( 2.0 ) ) + vec4<f32>( 1.0 ) ).xzyw * nodeConst13.xxyy ) );
	var nodeVar1 : vec3<f32> = vec3<f32>( nodeConst14.xy, nodeConst12.x );
	var nodeVar2 : vec3<f32> = vec3<f32>( nodeConst14.zw, nodeConst12.y );
	let nodeConst15 = vec4<f32>( nodeConst9.zw, nodeConst10.zw );
	let nodeConst16 = ( nodeConst15.xzyw + ( ( ( floor( nodeConst15 ) * vec4<f32>( 2.0 ) ) + vec4<f32>( 1.0 ) ).xzyw * nodeConst13.zzww ) );
	var nodeVar3 : vec3<f32> = vec3<f32>( nodeConst16.xy, nodeConst12.z );
	var nodeVar4 : vec3<f32> = vec3<f32>( nodeConst16.zw, nodeConst12.w );
	let nodeConst17 = inverseSqrt( vec4<f32>( dot( nodeVar1, nodeVar1 ), dot( nodeVar2, nodeVar2 ), dot( nodeVar3, nodeVar3 ), dot( nodeVar4, nodeVar4 ) ) );
	nodeVar1 = ( nodeVar1 * vec3<f32>( nodeConst17.x ) );
	nodeVar2 = ( nodeVar2 * vec3<f32>( nodeConst17.y ) );
	nodeVar3 = ( nodeVar3 * vec3<f32>( nodeConst17.z ) );
	nodeVar4 = ( nodeVar4 * vec3<f32>( nodeConst17.w ) );
	let nodeConst18 = ( ( nodeConst1 - nodeConst3 ) + vec3<f32>( nodeConst0.x ) );
	let nodeConst19 = ( ( nodeConst1 - nodeConst4 ) + vec3<f32>( nodeConst0.y ) );
	let nodeConst20 = ( nodeConst1 - vec4<f32>( 0.0, 0.5, 1.0, 2.0 ).yyy );
	let nodeConst21 = max( ( vec4<f32>( 0.6 ) - vec4<f32>( dot( nodeConst1, nodeConst1 ), dot( nodeConst18, nodeConst18 ), dot( nodeConst19, nodeConst19 ), dot( nodeConst20, nodeConst20 ) ) ), vec4<f32>( 0.0 ) );

	return ( 0.5 + ( 12.0 * dot( ( ( nodeConst21 * nodeConst21 ) * nodeConst21 ), vec4<f32>( dot( nodeVar1, nodeConst1 ), dot( nodeVar2, nodeConst18 ), dot( nodeVar3, nodeConst19 ), dot( nodeVar4, nodeConst20 ) ) ) ) );

}




@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) positionLocal : vec3<f32>,
	@location( 2 ) v_normalViewGeometry : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( vec3<f32>( 0.0, 0.0, 0.0 ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform0 );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar0 = ( object.nodeUniform1 * vec4<f32>( render.cameraPosition, 1.0 ) ).xyz;
	nodeVar1 = ( positionLocal - nodeVar0 );
	nodeVar2 = min( ( ( object.nodeUniform3 - nodeVar0 ) / nodeVar1 ), ( ( object.nodeUniform4 - nodeVar0 ) / nodeVar1 ) );
	nodeVar3 = clamp( max( max( nodeVar2.x, nodeVar2.y ), nodeVar2.z ), 0.0, 1.0 );
	nodeVar4 = mix( render.cameraPosition, v_positionWorld, nodeVar3 );
	nodeVar5 = ( length( ( object.nodeUniform6 * vec4<f32>( ( object.nodeUniform4 - object.nodeUniform3 ), 0.0 ) ).xyz ) / f32( object.nodeUniform7 ) );
	let nodeConst0 = ( v_positionWorld - nodeVar4 );
	nodeVar6 = normalize( nodeConst0 );
	nodeVar7 = 0.0;
	nodeVar8 = vec3<f32>( 1.0, 1.0, 1.0 );
	nodeVar7 = ( nodeVar7 + ( fract( ( fn33( fragCoord.xy ) + ( f32( render.nodeUniform8 ) * 0.618033988749895 ) ) ) * nodeVar5 ) );
	let nodeConst1 = length( nodeConst0 );

	for ( var i : i32 = 0; i < i32( min( ceil( ( nodeConst1 / nodeVar5 ) ), f32( object.nodeUniform7 ) ) ); i ++ ) {

		nodeVar9 = vec3<f32>( 0.0 );

		if ( ( 1.0 == 1.0 ) ) {

			nodeVar11 = vec3<f32>( 0.0, 0.0, 0.0 );
			let nodeConst2 = clamp( ( ( ( ( render.nodeUniform10 / 8.34 ) * 0.5 ) + 0.2 ) + render.nodeUniform11 ), 0.0, 1.0 );
			nodeVar11 = mix( vec3<f32>( 0.0, 0.0, 0.0 ), render.nodeUniform9, smoothstep( 0.05, 0.35, nodeConst2 ) );
			nodeVar11 = mix( nodeVar11, render.nodeUniform12, smoothstep( 0.35, 0.65, nodeConst2 ) );
			nodeVar11 = mix( nodeVar11, render.nodeUniform13, smoothstep( 0.65, 1.0, nodeConst2 ) );
			workingLuminanceCoefficients = vec3<f32>( 0.2126, 0.7152, 0.0722 );
			nodeVar10 = fn44( fn42( nodeVar11, render.nodeUniform14, workingLuminanceCoefficients ), render.nodeUniform15 );

		} else {

			nodeVar12 = vec3<f32>( 0.0, 0.0, 0.0 );
			let nodeConst3 = vec3<f32>( 0.0, render.nodeUniform18, 0.0 );
			let nodeConst4 = length( ( v_positionWorld - ( ( render.nodeUniform16 + render.nodeUniform17 ) + ( nodeConst3 * vec3<f32>( clamp( ( dot( ( v_positionWorld - render.nodeUniform16 ), nodeConst3 ) / dot( nodeConst3, nodeConst3 ) ), 0.0, 1.0 ) ) ) ) ) );
			let nodeConst5 = ( v_positionWorld.xz - render.nodeUniform16.xz );
			let nodeConst6 = atan2( nodeConst5.y, nodeConst5.x );
			let nodeConst7 = clamp( ( clamp( ( 1.0 - ( nodeConst4 / render.nodeUniform19 ) ), 0.0, 1.0 ) * mix( ( ( ( ( ( ( ( fn84( vec3<f32>( ( v_positionWorld.x * ( 0.6 * render.nodeUniform20 ) ), ( render.nodeUniform21 * 1.2 ), ( v_positionWorld.z * ( 0.6 * render.nodeUniform20 ) ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * 0.65 ) + ( ( ( ( ( fn84( vec3<f32>( ( v_positionWorld.x * ( 1.5 * render.nodeUniform20 ) ), ( render.nodeUniform21 * 2.5 ), ( v_positionWorld.z * ( 1.5 * render.nodeUniform20 ) ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ) * 0.35 ) ) * ( ( mix( 1.0, ( ( ( ( fn84( vec3<f32>( ( cos( nodeConst6 ) * ( 1.5 * render.nodeUniform20 ) ), ( sin( nodeConst6 ) * ( 1.5 * render.nodeUniform20 ) ), ( render.nodeUniform21 * 0.6 ) ) ) * 1.0 ) + 0.0 ) * 0.5 ) + 0.5 ), smoothstep( 0.0, render.nodeUniform22, length( nodeConst5 ) ) ) * 0.5 ) + 0.5 ) ), 1.0, clamp( ( nodeConst4 / render.nodeUniform23 ), 0.0, 1.0 ) ) ), 0.0, 1.0 );
			nodeVar12 = mix( vec3<f32>( 0.0, 0.0, 0.0 ), render.nodeUniform9, smoothstep( 0.05, 0.35, nodeConst7 ) );
			nodeVar12 = mix( nodeVar12, render.nodeUniform12, smoothstep( 0.35, 0.65, nodeConst7 ) );
			nodeVar12 = mix( nodeVar12, render.nodeUniform13, smoothstep( 0.65, 1.0, nodeConst7 ) );
			workingLuminanceCoefficients = vec3<f32>( 0.2126, 0.7152, 0.0722 );
			nodeVar10 = fn44( fn42( nodeVar12, render.nodeUniform14, workingLuminanceCoefficients ), render.nodeUniform15 );

		}


		if ( ( 1.0 == 1.0 ) ) {

			nodeVar13 = render.nodeUniform26;

		} else {

			nodeVar13 = render.nodeUniform27;

		}


		if ( ( 1.0 == 1.0 ) ) {

			let nodeConst3 = vec3<f32>( 0.0, render.nodeUniform18, 0.0 );
			let nodeConst4 = length( ( v_positionWorld - ( ( render.nodeUniform16 + render.nodeUniform17 ) + ( nodeConst3 * vec3<f32>( clamp( ( dot( ( v_positionWorld - render.nodeUniform16 ), nodeConst3 ) / dot( nodeConst3, nodeConst3 ) ), 0.0, 1.0 ) ) ) ) ) );
			nodeVar14 = ( ( 1.0 / ( pow( nodeConst4, 2.0 ) + pow( 1.2, 2.0 ) ) ) / ( 1.0 / max( pow( length( ( v_positionWorld - render.nodeUniform16 ) ), 2.0 ), 0.01 ) ) );

		} else {

			nodeVar14 = 1.0;

		}


		if ( ( 1.0 == 1.0 ) ) {

			let nodeConst3 = vec3<f32>( 0.0, render.nodeUniform18, 0.0 );
			let nodeConst4 = length( ( v_positionWorld - ( ( render.nodeUniform16 + render.nodeUniform17 ) + ( nodeConst3 * vec3<f32>( clamp( ( dot( ( v_positionWorld - render.nodeUniform16 ), nodeConst3 ) / dot( nodeConst3, nodeConst3 ) ), 0.0, 1.0 ) ) ) ) ) );
			nodeVar15 = mix( render.nodeUniform29, render.nodeUniform30, smoothstep( 0.0, 1.0, clamp( ( nodeConst4 / render.nodeUniform31 ), 0.0, 1.0 ) ) );

		} else {

			nodeVar15 = 1.0;

		}

		let nodeConst8 = ( nodeVar4 + ( nodeVar6 * vec3<f32>( nodeVar7 ) ) );
		nodeVar16 = ( ( ( ( ( ( ( ( ( nodeVar10 * vec3<f32>( pow( max( ( render.nodeUniform10 / 8.34 ), 0.0 ), 4.0 ) ) ) * vec3<f32>( max( ( render.nodeUniform24 / 11.02 ), 0.0 ) ) ) * vec3<f32>( render.nodeUniform25 ) ) * vec3<f32>( nodeVar13 ) ) * vec3<f32>( render.nodeUniform28 ) ) * vec3<f32>( smoothstep( 0.0, 3.0, render.nodeUniform21 ) ) ) * vec3<f32>( nodeVar14 ) ) * vec3<f32>( nodeVar15 ) ) * vec3<f32>( fn54( length( ( render.nodeUniform32 - ( render.cameraViewMatrix * vec4<f32>( nodeConst8, 1.0 ) ).xyz ) ), render.nodeUniform34, render.nodeUniform35 ) ) );
		nodeVar9 = ( nodeVar9 + nodeVar16 );
		shadowPositionWorld = nodeConst8;
		normalViewGeometry = normalize( v_normalViewGeometry );
		NORMAL_normalView = ( normalViewGeometry * vec3<f32>( -1.0 ) );
		normalView = NORMAL_normalView;
		normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
		let nodeConst9 = ( render.nodeUniform38 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform41 ) ) ), 1.0 ) );
		let nodeConst10 = ( nodeConst9.xyz / vec3<f32>( nodeConst9.w ) );
		let nodeConst11 = vec3<f32>( nodeConst10.x, ( 1.0 - nodeConst10.y ), ( nodeConst10.z + render.nodeUniform42 ) );
		nodeVar17 = textureSample( nodeUniform37, nodeUniform37_sampler, nodeConst11.xy );

		if ( ( ( ( ( ( nodeConst11.x >= 0.0 ) && ( nodeConst11.x <= 1.0 ) ) && ( nodeConst11.y >= 0.0 ) ) && ( nodeConst11.y <= 1.0 ) ) && ( nodeConst11.z <= 1.0 ) ) ) {

			nodeVar19 = textureSampleCompare( nodeUniform43, nodeUniform43_sampler, nodeConst11.xy, nodeConst11.z );
			nodeVar18 = nodeVar19;

		} else {

			nodeVar18 = 1.0;

		}

		nodeVar20 = mix( vec4<f32>( 1.0 ), mix( nodeVar17, vec4<f32>( 1.0 ), vec4<f32>( nodeVar18 ) ), ( render.nodeUniform44 * nodeVar17.w ) );
		let nodeConst12 = ( render.nodeUniform47 - ( render.cameraViewMatrix * vec4<f32>( nodeConst8, 1.0 ) ).xyz );
		nodeVar21 = ( ( ( vec4<f32>( render.nodeUniform36, 1.0 ) * nodeVar20 ) * vec4<f32>( smoothstep( render.nodeUniform45, render.nodeUniform46, dot( normalize( nodeConst12 ), normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform48 - render.nodeUniform49 ), 0.0 ) ).xyz ) ) ) ) ) * vec4<f32>( fn54( length( nodeConst12 ), render.nodeUniform50, render.nodeUniform51 ) ) ).xyz;
		nodeVar21 = ( vec4<f32>( nodeVar21, 1.0 ) * nodeVar20 ).xyz;
		nodeVar9 = ( nodeVar9 + nodeVar21 );
		nodeVar22 = ( ( ( nodeConst8 - vec3<f32>( 0.0, 6.0, 0.0 ) ) / object.nodeUniform52 ) + vec3<f32>( 0.5 ) );
		nodeVar23 = textureSampleLevel( nodeUniform53, nodeUniform53_sampler, nodeVar22, 0.0 );
		nodeVar24 = clamp( ( nodeVar22 + ( ( nodeVar23.xyz / object.nodeUniform52 ) * vec3<f32>( 0.15 ) ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		nodeVar25 = textureSampleLevel( nodeUniform54, nodeUniform54_sampler, nodeVar24, 0.0 );
		nodeVar25.x = ( nodeVar25.x * ( ( fn143( ( ( nodeConst8 * vec3<f32>( 5.5 ) ) + vec3<f32>( 0.0, ( - ( nodeVar25.z * 0.8 ) ), 0.0 ) ) ) * 0.35 ) + 0.85 ) );
		let nodeConst13 = min( nodeVar24, ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar24 ) );
		nodeVar25.x = ( nodeVar25.x * smoothstep( 0.0, 0.06, min( nodeConst13.x, min( nodeConst13.y, nodeConst13.z ) ) ) );
		nodeVar26 = 0.0;
		let nodeConst14 = normalize( ( object.nodeUniform55 - nodeConst8 ) );
		let nodeConst15 = ( ( ( ( nodeConst8 + ( nodeConst14 * vec3<f32>( 0.175 ) ) ) - vec3<f32>( 0.0, 6.0, 0.0 ) ) / object.nodeUniform52 ) + vec3<f32>( 0.5 ) );
		nodeVar27 = textureSampleLevel( nodeUniform54, nodeUniform54_sampler, nodeConst15, 0.0 );
		let nodeConst16 = min( nodeConst15, ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeConst15 ) );
		nodeVar26 = ( nodeVar26 + ( nodeVar27.x * smoothstep( 0.0, 0.06, min( nodeConst16.x, min( nodeConst16.y, nodeConst16.z ) ) ) ) );
		let nodeConst17 = ( ( ( ( nodeConst8 + ( nodeConst14 * vec3<f32>( 0.5249999999999999 ) ) ) - vec3<f32>( 0.0, 6.0, 0.0 ) ) / object.nodeUniform52 ) + vec3<f32>( 0.5 ) );
		nodeVar28 = textureSampleLevel( nodeUniform54, nodeUniform54_sampler, nodeConst17, 0.0 );
		let nodeConst18 = min( nodeConst17, ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeConst17 ) );
		nodeVar26 = ( nodeVar26 + ( nodeVar28.x * smoothstep( 0.0, 0.06, min( nodeConst18.x, min( nodeConst18.y, nodeConst18.z ) ) ) ) );
		let nodeConst19 = ( ( nodeVar26 * 0.35 ) * object.nodeUniform56 );
		let nodeConst20 = exp( ( - nodeConst19 ) );
		let nodeConst21 = mix( nodeConst20, ( nodeConst20 + ( exp( ( - ( nodeConst19 * 0.25 ) ) ) * 0.5 ) ), object.nodeUniform57 );
		let nodeConst22 = ( object.nodeUniform60 * object.nodeUniform60 );
		nodeVar29 = ( ( ( vec3<f32>( nodeVar25.x ) * vec3<f32>( clamp( ( mix( nodeConst21, ( nodeConst21 * ( 1.0 - exp( ( - ( nodeConst19 * 2.0 ) ) ) ) ), object.nodeUniform58 ) + object.nodeUniform59 ), 0.0, 1.0 ) ) ) * vec3<f32>( ( ( ( ( 1.0 - nodeConst22 ) / pow( ( ( 1.0 + nodeConst22 ) - ( ( 2.0 * object.nodeUniform60 ) * clamp( dot( normalize( ( render.cameraPosition - nodeConst8 ) ), nodeConst14 ), -1.0, 1.0 ) ) ), 1.5 ) ) * 0.079577 ) * 12.56637 ) ) ) * vec3<f32>( 0.01 ) );
		nodeVar30 = ( nodeVar9 * nodeVar29 );
		nodeVar31 = ( ( ( nodeConst8 - vec3<f32>( 0.0, 6.0, 0.0 ) ) / object.nodeUniform52 ) + vec3<f32>( 0.5 ) );
		nodeVar32 = textureSampleLevel( nodeUniform53, nodeUniform53_sampler, nodeVar31, 0.0 );
		nodeVar33 = clamp( ( nodeVar31 + ( ( nodeVar32.xyz / object.nodeUniform52 ) * vec3<f32>( 0.15 ) ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );
		nodeVar34 = textureSampleLevel( nodeUniform54, nodeUniform54_sampler, nodeVar33, 0.0 );
		nodeVar34.x = ( nodeVar34.x * ( ( fn143( ( ( nodeConst8 * vec3<f32>( 5.5 ) ) + vec3<f32>( 0.0, ( - ( nodeVar34.z * 0.8 ) ), 0.0 ) ) ) * 0.35 ) + 0.85 ) );
		let nodeConst23 = min( nodeVar33, ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar33 ) );
		nodeVar34.x = ( nodeVar34.x * smoothstep( 0.0, 0.06, min( nodeConst23.x, min( nodeConst23.y, nodeConst23.z ) ) ) );
		nodeVar35 = vec3<f32>( 0.0, 0.0, 0.0 );
		let nodeConst24 = clamp( nodeVar34.y, 0.0, 1.0 );
		nodeVar35 = mix( vec3<f32>( 0.0, 0.0, 0.0 ), render.nodeUniform9, smoothstep( 0.05, 0.35, nodeConst24 ) );
		nodeVar35 = mix( nodeVar35, render.nodeUniform12, smoothstep( 0.35, 0.65, nodeConst24 ) );
		nodeVar35 = mix( nodeVar35, render.nodeUniform13, smoothstep( 0.65, 1.0, nodeConst24 ) );
		nodeVar30 = ( nodeVar30 + ( ( ( fn44( ( ( nodeVar35 * vec3<f32>( pow( nodeVar34.y, ( 6.0 - object.nodeUniform61 ) ) ) ) * vec3<f32>( render.nodeUniform25 ) ), render.nodeUniform15 ) * vec3<f32>( ( nodeVar34.x + 0.15 ) ) ) * vec3<f32>( ( 400.0 / pow( length( ( nodeConst8 - object.nodeUniform55 ) ), 2.0 ) ) ) ) * vec3<f32>( 0.01 ) ) );

		if ( ( nodeVar7 < nodeConst1 ) ) {

			nodeVar36 = nodeVar5;

		} else {

			nodeVar36 = 0.0;

		}

		nodeVar37 = ( nodeVar29 * vec3<f32>( nodeVar36 ) );
		nodeVar38 = exp( ( - nodeVar37 ) );

		nodeVar39 = select( vec3<f32>( 1.0 ), ( ( vec3<f32>( 1.0 ) - nodeVar38 ) / nodeVar37 ), ( nodeVar37 > vec3<f32>( 0.001 ) ) );

		nodeVar30 = ( nodeVar30 * ( nodeVar39 * vec3<f32>( nodeVar36 ) ) );
		nodeVar40 = ( nodeVar40 + ( nodeVar30 * nodeVar8 ) );
		nodeVar8 = ( nodeVar8 * nodeVar38 );

		if ( ( max( max( nodeVar8.x, nodeVar8.y ), nodeVar8.z ) < 0.0001 ) ) {

			break;
			

		}

		nodeVar7 = ( nodeVar7 + nodeVar5 );

	}

	nodeVar40 = ( nodeVar40 * vec3<f32>( DiffuseColor.w ) );
	DiffuseColor.w = ( DiffuseColor.w * ( 1.0 - dot( nodeVar8, vec3<f32>( 0.3333333333333333, 0.3333333333333333, 0.3333333333333333 ) ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	outgoingLight = nodeVar40;

	// result

	output.color = max( vec4<f32>( outgoingLight, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
