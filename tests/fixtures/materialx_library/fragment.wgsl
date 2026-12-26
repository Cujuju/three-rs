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

struct renderStruct {
	nodeUniform0 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform4 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;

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


fn fn77 ( x : i32, y : i32 ) -> u32 {

	var nodeVar0 : i32;
	var nodeVar1 : i32;
	var nodeVar2 : u32;
	var nodeVar3 : u32;
	var nodeVar4 : u32;
	var nodeVar5 : u32;

	nodeVar0 = y;
	nodeVar1 = x;
	nodeVar2 = 2u;
	nodeVar3 = 0u;
	nodeVar4 = 0u;
	nodeVar5 = 0u;
	nodeVar5 = ( ( 3735928559u + ( nodeVar2 << 2u ) ) + 13u );
	nodeVar4 = nodeVar5;
	nodeVar3 = nodeVar4;
	nodeVar3 = ( nodeVar3 + u32( nodeVar1 ) );
	nodeVar4 = ( nodeVar4 + u32( nodeVar0 ) );

	return fn73( nodeVar3, nodeVar4, nodeVar5 );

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


fn fn63 ( hash : u32, x : f32, y : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : u32;
	var nodeVar3 : u32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;

	nodeVar0 = y;
	nodeVar1 = x;
	nodeVar2 = hash;
	nodeVar3 = ( nodeVar2 & 7u );
	nodeVar4 = fn56( ( nodeVar3 < 4u ), nodeVar1, nodeVar0 );
	nodeVar5 = ( 2.0 * fn56( ( nodeVar3 < 4u ), nodeVar0, nodeVar1 ) );

	return ( fn57( nodeVar4, bool( ( nodeVar3 & 1u ) ) ) + fn57( nodeVar5, bool( ( nodeVar3 & 2u ) ) ) );

}


fn fn59 ( v0 : f32, v1 : f32, v2 : f32, v3 : f32, s : f32, t : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;

	nodeVar0 = t;
	nodeVar1 = s;
	nodeVar2 = v3;
	nodeVar3 = v2;
	nodeVar4 = v1;
	nodeVar5 = v0;
	nodeVar6 = ( 1.0 - nodeVar1 );

	return ( ( ( 1.0 - nodeVar0 ) * ( ( nodeVar5 * nodeVar6 ) + ( nodeVar4 * nodeVar1 ) ) ) + ( nodeVar0 * ( ( nodeVar3 * nodeVar6 ) + ( nodeVar2 * nodeVar1 ) ) ) );

}


fn fn67 ( v : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = v;

	return ( 0.6616 * nodeVar0 );

}


fn fn83 ( p : vec2<f32> ) -> f32 {

	var nodeVar0 : vec2<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;

	nodeVar0 = p;
	nodeVar1 = 0;
	nodeVar2 = 0;
	nodeVar3 = nodeVar0.x;
	nodeVar1 = fn58( nodeVar3 );
	nodeVar4 = ( nodeVar3 - f32( nodeVar1 ) );
	nodeVar5 = nodeVar0.y;
	nodeVar2 = fn58( nodeVar5 );
	nodeVar6 = ( nodeVar5 - f32( nodeVar2 ) );
	nodeVar7 = fn75( nodeVar4 );
	nodeVar8 = fn75( nodeVar6 );
	nodeVar9 = fn59( fn63( fn77( nodeVar1, nodeVar2 ), nodeVar4, nodeVar6 ), fn63( fn77( ( nodeVar1 + 1 ), nodeVar2 ), ( nodeVar4 - 1.0 ), nodeVar6 ), fn63( fn77( nodeVar1, ( nodeVar2 + 1 ) ), nodeVar4, ( nodeVar6 - 1.0 ) ), fn63( fn77( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ) ), ( nodeVar4 - 1.0 ), ( nodeVar6 - 1.0 ) ), nodeVar7, nodeVar8 );

	return fn67( nodeVar9 );

}


fn t_noise_float_2 ( a0 : vec2<f32> ) -> f32 {

	


	return ( ( fn83( a0 ) * 1.0 ) + 0.0 );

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


fn t_noise_float_3 ( a0 : vec3<f32> ) -> f32 {

	


	return ( ( fn84( a0 ) * 1.0 ) + 0.0 );

}


fn fn81 ( x : i32, y : i32 ) -> vec3<u32> {

	var nodeVar0 : i32;
	var nodeVar1 : i32;
	var nodeVar2 : u32;
	var nodeVar3 : vec3<u32>;

	nodeVar0 = y;
	nodeVar1 = x;
	nodeVar2 = fn77( nodeVar1, nodeVar0 );
	nodeVar3 = vec3<u32>( 0u, 0u, 0u );
	nodeVar3.x = ( nodeVar2 & 255u );
	nodeVar3.y = ( ( nodeVar2 >> 8u ) & 255u );
	nodeVar3.z = ( ( nodeVar2 >> 16u ) & 255u );

	return nodeVar3;

}


fn fn65 ( hash : vec3<u32>, x : f32, y : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : vec3<u32>;

	nodeVar0 = y;
	nodeVar1 = x;
	nodeVar2 = hash;

	return vec3<f32>( fn63( nodeVar2.x, nodeVar1, nodeVar0 ), fn63( nodeVar2.y, nodeVar1, nodeVar0 ), fn63( nodeVar2.z, nodeVar1, nodeVar0 ) );

}


fn fn60 ( v0 : vec3<f32>, v1 : vec3<f32>, v2 : vec3<f32>, v3 : vec3<f32>, s : f32, t : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : vec3<f32>;
	var nodeVar3 : vec3<f32>;
	var nodeVar4 : vec3<f32>;
	var nodeVar5 : vec3<f32>;
	var nodeVar6 : f32;

	nodeVar0 = t;
	nodeVar1 = s;
	nodeVar2 = v3;
	nodeVar3 = v2;
	nodeVar4 = v1;
	nodeVar5 = v0;
	nodeVar6 = ( 1.0 - nodeVar1 );

	return ( ( vec3<f32>( ( 1.0 - nodeVar0 ) ) * ( ( nodeVar5 * vec3<f32>( nodeVar6 ) ) + ( nodeVar4 * vec3<f32>( nodeVar1 ) ) ) ) + ( vec3<f32>( nodeVar0 ) * ( ( nodeVar3 * vec3<f32>( nodeVar6 ) ) + ( nodeVar2 * vec3<f32>( nodeVar1 ) ) ) ) );

}


fn fn69 ( v : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = v;

	return ( vec3<f32>( 0.6616 ) * nodeVar0 );

}


fn fn85 ( p : vec2<f32> ) -> vec3<f32> {

	var nodeVar0 : vec2<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : vec3<f32>;

	nodeVar0 = p;
	nodeVar1 = 0;
	nodeVar2 = 0;
	nodeVar3 = nodeVar0.x;
	nodeVar1 = fn58( nodeVar3 );
	nodeVar4 = ( nodeVar3 - f32( nodeVar1 ) );
	nodeVar5 = nodeVar0.y;
	nodeVar2 = fn58( nodeVar5 );
	nodeVar6 = ( nodeVar5 - f32( nodeVar2 ) );
	nodeVar7 = fn75( nodeVar4 );
	nodeVar8 = fn75( nodeVar6 );
	nodeVar9 = fn60( fn65( fn81( nodeVar1, nodeVar2 ), nodeVar4, nodeVar6 ), fn65( fn81( ( nodeVar1 + 1 ), nodeVar2 ), ( nodeVar4 - 1.0 ), nodeVar6 ), fn65( fn81( nodeVar1, ( nodeVar2 + 1 ) ), nodeVar4, ( nodeVar6 - 1.0 ) ), fn65( fn81( ( nodeVar1 + 1 ), ( nodeVar2 + 1 ) ), ( nodeVar4 - 1.0 ), ( nodeVar6 - 1.0 ) ), nodeVar7, nodeVar8 );

	return fn69( nodeVar9 );

}


fn t_noise_vec3_2 ( a0 : vec2<f32> ) -> vec3<f32> {

	


	return ( ( fn85( a0 ) * vec3<f32>( 1.0 ) ) + vec3<f32>( 0.0 ) );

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


fn t_noise_vec3_3 ( a0 : vec3<f32> ) -> vec3<f32> {

	


	return ( ( fn86( a0 ) * vec3<f32>( 2.0 ) ) + vec3<f32>( 0.5 ) );

}


fn fn116 ( p : vec2<f32> ) -> vec4<f32> {

	


	return vec4<f32>( fn85( p ), fn83( ( p + vec2<f32>( 19.0, 73.0 ) ) ) );

}


fn t_noise_vec4_2 ( a0 : vec2<f32> ) -> vec4<f32> {

	


	return ( ( fn116( a0 ) * vec4<f32>( 1.0 ) ) + vec4<f32>( 0.0 ) );

}


fn fn117 ( p : vec3<f32> ) -> vec4<f32> {

	


	return vec4<f32>( fn86( p ), fn84( ( p + vec3<f32>( 19.0, 73.0, 29.0 ) ) ) );

}


fn t_noise_vec4_3 ( a0 : vec3<f32> ) -> vec4<f32> {

	


	return ( ( fn117( a0 ) * vec4<f32>( 1.0 ) ) + vec4<f32>( 0.0 ) );

}


fn fn74 ( bits : u32 ) -> f32 {

	var nodeVar0 : u32;

	nodeVar0 = bits;

	return ( f32( nodeVar0 ) / 4294967295.0 );

}


fn fn88 ( p : vec2<f32> ) -> f32 {

	var nodeVar0 : vec2<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;

	nodeVar0 = p;
	nodeVar1 = fn58( nodeVar0.x );
	nodeVar2 = fn58( nodeVar0.y );

	return fn74( fn77( nodeVar1, nodeVar2 ) );

}


fn t_cell_noise_float_2 ( a0 : vec2<f32> ) -> f32 {

	


	return fn88( a0 );

}


fn fn89 ( p : vec3<f32> ) -> f32 {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : i32;

	nodeVar0 = p;
	nodeVar1 = fn58( nodeVar0.x );
	nodeVar2 = fn58( nodeVar0.y );
	nodeVar3 = fn58( nodeVar0.z );

	return fn74( fn78( nodeVar1, nodeVar2, nodeVar3 ) );

}


fn t_cell_noise_float_3 ( a0 : vec3<f32> ) -> f32 {

	


	return fn89( a0 );

}


fn fn92 ( p : vec2<f32> ) -> vec3<f32> {

	var nodeVar0 : vec2<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;

	nodeVar0 = p;
	nodeVar1 = fn58( nodeVar0.x );
	nodeVar2 = fn58( nodeVar0.y );

	return vec3<f32>( fn74( fn78( nodeVar1, nodeVar2, 0 ) ), fn74( fn78( nodeVar1, nodeVar2, 1 ) ), fn74( fn78( nodeVar1, nodeVar2, 2 ) ) );

}


fn t_cell_noise_vec3_2 ( a0 : vec2<f32> ) -> vec3<f32> {

	


	return fn92( a0 );

}


fn fn72 ( a : u32, b : u32, c : u32 ) -> vec3<u32> {

	var nodeVar0 : u32;
	var nodeVar1 : u32;
	var nodeVar2 : u32;

	nodeVar0 = a;
	nodeVar1 = b;
	nodeVar2 = c;
	nodeVar0 = ( nodeVar0 - nodeVar2 );
	nodeVar0 = ( nodeVar0 ^ fn71( nodeVar2, 4 ) );
	nodeVar2 = ( nodeVar2 + nodeVar1 );
	nodeVar1 = ( nodeVar1 - nodeVar0 );
	nodeVar1 = ( nodeVar1 ^ fn71( nodeVar0, 6 ) );
	nodeVar0 = ( nodeVar0 + nodeVar2 );
	nodeVar2 = ( nodeVar2 - nodeVar1 );
	nodeVar2 = ( nodeVar2 ^ fn71( nodeVar1, 8 ) );
	nodeVar1 = ( nodeVar1 + nodeVar0 );
	nodeVar0 = ( nodeVar0 - nodeVar2 );
	nodeVar0 = ( nodeVar0 ^ fn71( nodeVar2, 16 ) );
	nodeVar2 = ( nodeVar2 + nodeVar1 );
	nodeVar1 = ( nodeVar1 - nodeVar0 );
	nodeVar1 = ( nodeVar1 ^ fn71( nodeVar0, 19 ) );
	nodeVar0 = ( nodeVar0 + nodeVar2 );
	nodeVar2 = ( nodeVar2 - nodeVar1 );
	nodeVar2 = ( nodeVar2 ^ fn71( nodeVar1, 4 ) );
	nodeVar1 = ( nodeVar1 + nodeVar0 );

	return vec3<u32>( nodeVar0, nodeVar1, nodeVar2 );

}


fn fn93 ( p : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : i32;
	var nodeVar4 : u32;
	var nodeVar5 : u32;
	var nodeVar6 : u32;
	var nodeVar7 : u32;
	var nodeVar8 : vec3<u32>;

	nodeVar0 = p;
	nodeVar1 = i32( floor( nodeVar0.x ) );
	nodeVar2 = i32( floor( nodeVar0.y ) );
	nodeVar3 = i32( floor( nodeVar0.z ) );
	nodeVar4 = 3735928588u;
	nodeVar5 = 0u;
	nodeVar6 = 0u;
	nodeVar7 = 0u;
	nodeVar7 = nodeVar4;
	nodeVar6 = nodeVar7;
	nodeVar5 = nodeVar6;
	nodeVar5 = ( nodeVar5 + u32( nodeVar1 ) );
	nodeVar6 = ( nodeVar6 + u32( nodeVar2 ) );
	nodeVar7 = ( nodeVar7 + u32( nodeVar3 ) );
	nodeVar8 = fn72( nodeVar5, nodeVar6, nodeVar7 );

	return vec3<f32>( fn74( fn73( nodeVar8.x, nodeVar8.y, nodeVar8.z ) ), fn74( fn73( ( nodeVar8.x + 1u ), nodeVar8.y, nodeVar8.z ) ), fn74( fn73( ( nodeVar8.x + 2u ), nodeVar8.y, nodeVar8.z ) ) );

}


fn t_cell_noise_vec3_3 ( a0 : vec3<f32> ) -> vec3<f32> {

	


	return fn93( a0 );

}


fn fn95 ( position : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : i32;
	var nodeVar2 : i32;
	var nodeVar3 : i32;
	var nodeVar4 : u32;
	var nodeVar5 : u32;
	var nodeVar6 : u32;
	var nodeVar7 : u32;
	var nodeVar8 : vec3<u32>;

	nodeVar0 = position;
	nodeVar1 = i32( floor( nodeVar0.x ) );
	nodeVar2 = i32( floor( nodeVar0.y ) );
	nodeVar3 = i32( floor( nodeVar0.z ) );
	nodeVar4 = 3735928588u;
	nodeVar5 = 0u;
	nodeVar6 = 0u;
	nodeVar7 = 0u;
	nodeVar7 = nodeVar4;
	nodeVar6 = nodeVar7;
	nodeVar5 = nodeVar6;
	nodeVar5 = ( nodeVar5 + u32( nodeVar1 ) );
	nodeVar6 = ( nodeVar6 + u32( nodeVar2 ) );
	nodeVar7 = ( nodeVar7 + u32( nodeVar3 ) );
	nodeVar8 = fn72( nodeVar5, nodeVar6, nodeVar7 );

	return vec3<f32>( fn74( fn73( nodeVar8.x, nodeVar8.y, nodeVar8.z ) ), fn74( fn73( ( nodeVar8.x + 1u ), nodeVar8.y, nodeVar8.z ) ), fn74( fn73( ( nodeVar8.x + 2u ), nodeVar8.y, nodeVar8.z ) ) );

}


fn fn102 ( p : vec3<f32>, x : i32, y : i32, z : i32, xoff : i32, yoff : i32, zoff : i32, jitter : f32, metric : i32 ) -> f32 {

	var nodeVar0 : i32;
	var nodeVar1 : f32;
	var nodeVar2 : i32;
	var nodeVar3 : i32;
	var nodeVar4 : i32;
	var nodeVar5 : i32;
	var nodeVar6 : i32;
	var nodeVar7 : i32;
	var nodeVar8 : vec3<f32>;
	var nodeVar9 : vec3<f32>;
	var nodeVar10 : vec3<f32>;
	var nodeVar11 : vec3<f32>;

	nodeVar0 = metric;
	nodeVar1 = jitter;
	nodeVar2 = zoff;
	nodeVar3 = yoff;
	nodeVar4 = xoff;
	nodeVar5 = z;
	nodeVar6 = y;
	nodeVar7 = x;
	nodeVar8 = p;
	nodeVar9 = fn95( vec3<f32>( f32( ( nodeVar7 + nodeVar4 ) ), f32( ( nodeVar6 + nodeVar3 ) ), f32( ( nodeVar5 + nodeVar2 ) ) ) );
	nodeVar9 = ( nodeVar9 - vec3<f32>( 0.5 ) );
	nodeVar9 = ( nodeVar9 * vec3<f32>( nodeVar1 ) );
	nodeVar9 = ( nodeVar9 + vec3<f32>( 0.5 ) );
	nodeVar10 = ( vec3<f32>( f32( nodeVar7 ), f32( nodeVar6 ), f32( nodeVar5 ) ) + nodeVar9 );
	nodeVar11 = ( nodeVar10 - nodeVar8 );

	if ( ( nodeVar0 == 2 ) ) {

		return ( ( abs( nodeVar11.x ) + abs( nodeVar11.y ) ) + abs( nodeVar11.z ) );

	}


	if ( ( nodeVar0 == 3 ) ) {

		return max( max( abs( nodeVar11.x ), abs( nodeVar11.y ) ), abs( nodeVar11.z ) );

	}


	return dot( nodeVar11, nodeVar11 );

}


fn fn103 ( position : vec3<f32>, jitter : f32, style : i32 ) -> f32 {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : f32;
	var nodeVar2 : i32;
	var nodeVar3 : i32;
	var nodeVar4 : i32;
	var nodeVar5 : i32;
	var nodeVar6 : f32;
	var nodeVar8 : f32;
	var nodeVar10 : f32;
	var nodeVar12 : vec3<f32>;
	var nodeVar13 : f32;
	var nodeVar14 : vec3<f32>;
	var nodeVar15 : f32;
	var nodeVar16 : vec3<f32>;
	var nodeVar17 : vec3<f32>;

	nodeVar0 = position;
	nodeVar1 = jitter;
	nodeVar2 = style;
	nodeVar3 = 0;
	nodeVar4 = 0;
	nodeVar5 = 0;
	nodeVar6 = nodeVar0.x;
	nodeVar3 = fn58( nodeVar6 );
	var nodeVar7 : f32 = ( nodeVar6 - f32( nodeVar3 ) );
	nodeVar8 = nodeVar0.y;
	nodeVar4 = fn58( nodeVar8 );
	var nodeVar9 : f32 = ( nodeVar8 - f32( nodeVar4 ) );
	nodeVar10 = nodeVar0.z;
	nodeVar5 = fn58( nodeVar10 );
	var nodeVar11 : f32 = ( nodeVar10 - f32( nodeVar5 ) );
	nodeVar12 = vec3<f32>( nodeVar7, nodeVar9, nodeVar11 );
	nodeVar13 = 1000000.0;
	nodeVar14 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var x : i32 = -1; x <= 1; x ++ ) {


		for ( var y : i32 = -1; y <= 1; y ++ ) {


			for ( var z : i32 = -1; z <= 1; z ++ ) {

				nodeVar15 = fn102( nodeVar12, x, y, z, nodeVar3, nodeVar4, nodeVar5, nodeVar1, 0 );
				nodeVar16 = fn95( vec3<f32>( f32( ( nodeVar3 + x ) ), f32( ( nodeVar4 + y ) ), f32( ( nodeVar5 + z ) ) ) );
				nodeVar16 = ( nodeVar16 - vec3<f32>( 0.5 ) );
				nodeVar16 = ( nodeVar16 * vec3<f32>( nodeVar1 ) );
				nodeVar16 = ( nodeVar16 + vec3<f32>( 0.5 ) );
				nodeVar17 = ( ( vec3<f32>( f32( x ), f32( y ), f32( z ) ) + nodeVar16 ) - nodeVar12 );

				if ( ( nodeVar15 < nodeVar13 ) ) {

					nodeVar13 = nodeVar15;
					nodeVar14 = nodeVar17;
					

				}


			}


		}


	}


	if ( ( nodeVar2 == 1 ) ) {

		nodeVar13 = fn89( ( nodeVar14 + nodeVar0 ) );
		

	} else {

		nodeVar13 = sqrt( nodeVar13 );
		

	}


	return nodeVar13;

}


fn t_worley_noise_float_2 ( a0 : vec2<f32> ) -> f32 {

	


	return fn103( vec3<f32>( a0, 0.0 ), 1.0, 0 );

}


fn t_worley_noise_float_3 ( a0 : vec3<f32> ) -> f32 {

	


	return fn103( a0, 0.5, 1 );

}


fn fn104 ( texcoord : vec2<f32>, jitter : f32, style : i32 ) -> f32 {

	var nodeVar0 : vec2<f32>;
	var nodeVar1 : f32;
	var nodeVar2 : i32;
	var nodeVar3 : vec2<f32>;
	var nodeVar4 : vec2<f32>;
	var nodeVar5 : f32;
	var nodeVar6 : vec2<f32>;
	var nodeVar7 : vec2<f32>;
	var nodeVar8 : vec2<f32>;
	var nodeVar9 : vec2<f32>;
	var nodeVar10 : vec2<f32>;
	var nodeVar11 : f32;

	nodeVar0 = texcoord;
	nodeVar1 = jitter;
	nodeVar2 = style;
	nodeVar3 = floor( nodeVar0 );
	nodeVar4 = vec2<f32>( fract( nodeVar0.x ), fract( nodeVar0.y ) );
	nodeVar5 = 1000000.0;
	nodeVar6 = vec2<f32>( 0.0, 0.0 );

	for ( var x : i32 = -1; x <= 1; x ++ ) {


		for ( var y : i32 = -1; y <= 1; y ++ ) {

			nodeVar7 = vec2<f32>( f32( x ), f32( y ) );
			nodeVar8 = vec2<f32>( ( nodeVar7.x + nodeVar3.x ), ( nodeVar7.y + nodeVar3.y ) );
			nodeVar9 = vec2<f32>( fn89( vec3<f32>( nodeVar8.x, nodeVar8.y, 0.0 ) ), fn89( vec3<f32>( nodeVar8.x, nodeVar8.y, 1.0 ) ) );
			nodeVar9 = ( nodeVar9 - vec2<f32>( 0.5 ) );
			nodeVar9 = ( nodeVar9 * vec2<f32>( nodeVar1 ) );
			nodeVar9 = ( nodeVar9 + vec2<f32>( 0.5 ) );
			nodeVar10 = ( ( nodeVar7 + nodeVar9 ) - nodeVar4 );
			nodeVar11 = dot( nodeVar10, nodeVar10 );

			if ( ( nodeVar11 < nodeVar5 ) ) {

				nodeVar5 = nodeVar11;
				nodeVar6 = nodeVar10;
				

			}


		}


	}


	if ( ( nodeVar2 == 1 ) ) {

		nodeVar5 = fn88( ( nodeVar6 + nodeVar0 ) );
		

	} else {

		nodeVar5 = sqrt( nodeVar5 );
		

	}


	return nodeVar5;

}


fn t_worley_noise_float_2d ( a0 : vec2<f32> ) -> f32 {

	


	return fn104( a0, 1.0, 0 );

}


fn t_worley_noise_float_3d ( a0 : vec3<f32> ) -> f32 {

	


	return fn103( a0, 1.0, 0 );

}


fn fn101 ( p : vec2<f32>, x : i32, y : i32, xoff : i32, yoff : i32, jitter : f32, metric : i32 ) -> f32 {

	var nodeVar0 : i32;
	var nodeVar1 : f32;
	var nodeVar2 : i32;
	var nodeVar3 : i32;
	var nodeVar4 : i32;
	var nodeVar5 : i32;
	var nodeVar6 : vec2<f32>;
	var nodeVar7 : vec3<f32>;
	var nodeVar8 : vec2<f32>;
	var nodeVar9 : vec2<f32>;
	var nodeVar10 : vec2<f32>;

	nodeVar0 = metric;
	nodeVar1 = jitter;
	nodeVar2 = yoff;
	nodeVar3 = xoff;
	nodeVar4 = y;
	nodeVar5 = x;
	nodeVar6 = p;
	nodeVar7 = fn92( vec2<f32>( f32( ( nodeVar5 + nodeVar3 ) ), f32( ( nodeVar4 + nodeVar2 ) ) ) );
	nodeVar8 = vec2<f32>( nodeVar7.x, nodeVar7.y );
	nodeVar8 = ( nodeVar8 - vec2<f32>( 0.5 ) );
	nodeVar8 = ( nodeVar8 * vec2<f32>( nodeVar1 ) );
	nodeVar8 = ( nodeVar8 + vec2<f32>( 0.5 ) );
	nodeVar9 = ( vec2<f32>( f32( nodeVar5 ), f32( nodeVar4 ) ) + nodeVar8 );
	nodeVar10 = ( nodeVar9 - nodeVar6 );

	if ( ( nodeVar0 == 2 ) ) {

		return ( abs( nodeVar10.x ) + abs( nodeVar10.y ) );

	}


	if ( ( nodeVar0 == 3 ) ) {

		return max( abs( nodeVar10.x ), abs( nodeVar10.y ) );

	}


	return dot( nodeVar10, nodeVar10 );

}


fn fn105 ( p : vec2<f32>, jitter : f32, metric : i32 ) -> vec2<f32> {

	var nodeVar0 : i32;
	var nodeVar1 : f32;
	var nodeVar2 : vec2<f32>;
	var nodeVar3 : i32;
	var nodeVar4 : i32;
	var nodeVar5 : f32;
	var nodeVar7 : f32;
	var nodeVar9 : vec2<f32>;
	var nodeVar10 : vec2<f32>;
	var nodeVar11 : f32;

	nodeVar0 = metric;
	nodeVar1 = jitter;
	nodeVar2 = p;
	nodeVar3 = 0;
	nodeVar4 = 0;
	nodeVar5 = nodeVar2.x;
	nodeVar3 = fn58( nodeVar5 );
	var nodeVar6 : f32 = ( nodeVar5 - f32( nodeVar3 ) );
	nodeVar7 = nodeVar2.y;
	nodeVar4 = fn58( nodeVar7 );
	var nodeVar8 : f32 = ( nodeVar7 - f32( nodeVar4 ) );
	nodeVar9 = vec2<f32>( nodeVar6, nodeVar8 );
	nodeVar10 = vec2<f32>( 1000000.0, 1000000.0 );

	for ( var x : i32 = -1; x <= 1; x ++ ) {


		for ( var y : i32 = -1; y <= 1; y ++ ) {

			nodeVar11 = fn101( nodeVar9, x, y, nodeVar3, nodeVar4, nodeVar1, nodeVar0 );

			if ( ( nodeVar11 < nodeVar10.x ) ) {

				nodeVar10.y = nodeVar10.x;
				nodeVar10.x = nodeVar11;
				

			} else {


				if ( ( nodeVar11 < nodeVar10.y ) ) {

					nodeVar10.y = nodeVar11;
					

				}

				

			}


		}


	}


	if ( ( nodeVar0 == 0 ) ) {

		nodeVar10 = sqrt( nodeVar10 );
		

	}


	return nodeVar10;

}


fn t_worley_noise_vec2_2 ( a0 : vec2<f32> ) -> vec2<f32> {

	


	return fn105( a0, 1.0, 1 );

}


fn fn107 ( p : vec3<f32>, jitter : f32, metric : i32 ) -> vec2<f32> {

	var nodeVar0 : i32;
	var nodeVar1 : f32;
	var nodeVar2 : vec3<f32>;
	var nodeVar3 : i32;
	var nodeVar4 : i32;
	var nodeVar5 : i32;
	var nodeVar6 : f32;
	var nodeVar8 : f32;
	var nodeVar10 : f32;
	var nodeVar12 : vec3<f32>;
	var nodeVar13 : vec2<f32>;
	var nodeVar14 : f32;

	nodeVar0 = metric;
	nodeVar1 = jitter;
	nodeVar2 = p;
	nodeVar3 = 0;
	nodeVar4 = 0;
	nodeVar5 = 0;
	nodeVar6 = nodeVar2.x;
	nodeVar3 = fn58( nodeVar6 );
	var nodeVar7 : f32 = ( nodeVar6 - f32( nodeVar3 ) );
	nodeVar8 = nodeVar2.y;
	nodeVar4 = fn58( nodeVar8 );
	var nodeVar9 : f32 = ( nodeVar8 - f32( nodeVar4 ) );
	nodeVar10 = nodeVar2.z;
	nodeVar5 = fn58( nodeVar10 );
	var nodeVar11 : f32 = ( nodeVar10 - f32( nodeVar5 ) );
	nodeVar12 = vec3<f32>( nodeVar7, nodeVar9, nodeVar11 );
	nodeVar13 = vec2<f32>( 1000000.0, 1000000.0 );

	for ( var x : i32 = -1; x <= 1; x ++ ) {


		for ( var y : i32 = -1; y <= 1; y ++ ) {


			for ( var z : i32 = -1; z <= 1; z ++ ) {

				nodeVar14 = fn102( nodeVar12, x, y, z, nodeVar3, nodeVar4, nodeVar5, nodeVar1, nodeVar0 );

				if ( ( nodeVar14 < nodeVar13.x ) ) {

					nodeVar13.y = nodeVar13.x;
					nodeVar13.x = nodeVar14;
					

				} else {


					if ( ( nodeVar14 < nodeVar13.y ) ) {

						nodeVar13.y = nodeVar14;
						

					}

					

				}


			}


		}


	}


	if ( ( nodeVar0 == 0 ) ) {

		nodeVar13 = sqrt( nodeVar13 );
		

	}


	return nodeVar13;

}


fn t_worley_noise_vec2_3 ( a0 : vec3<f32> ) -> vec2<f32> {

	


	return fn107( a0, 1.0, 1 );

}


fn fn106 ( p : vec2<f32>, jitter : f32, metric : i32 ) -> vec3<f32> {

	var nodeVar0 : i32;
	var nodeVar1 : f32;
	var nodeVar2 : vec2<f32>;
	var nodeVar3 : i32;
	var nodeVar4 : i32;
	var nodeVar5 : f32;
	var nodeVar7 : f32;
	var nodeVar9 : vec2<f32>;
	var nodeVar10 : vec3<f32>;
	var nodeVar11 : f32;

	nodeVar0 = metric;
	nodeVar1 = jitter;
	nodeVar2 = p;
	nodeVar3 = 0;
	nodeVar4 = 0;
	nodeVar5 = nodeVar2.x;
	nodeVar3 = fn58( nodeVar5 );
	var nodeVar6 : f32 = ( nodeVar5 - f32( nodeVar3 ) );
	nodeVar7 = nodeVar2.y;
	nodeVar4 = fn58( nodeVar7 );
	var nodeVar8 : f32 = ( nodeVar7 - f32( nodeVar4 ) );
	nodeVar9 = vec2<f32>( nodeVar6, nodeVar8 );
	nodeVar10 = vec3<f32>( 1000000.0, 1000000.0, 1000000.0 );

	for ( var x : i32 = -1; x <= 1; x ++ ) {


		for ( var y : i32 = -1; y <= 1; y ++ ) {

			nodeVar11 = fn101( nodeVar9, x, y, nodeVar3, nodeVar4, nodeVar1, nodeVar0 );

			if ( ( nodeVar11 < nodeVar10.x ) ) {

				nodeVar10.z = nodeVar10.y;
				nodeVar10.y = nodeVar10.x;
				nodeVar10.x = nodeVar11;
				

			} else {


				if ( ( nodeVar11 < nodeVar10.y ) ) {

					nodeVar10.z = nodeVar10.y;
					nodeVar10.y = nodeVar11;
					

				} else {


					if ( ( nodeVar11 < nodeVar10.z ) ) {

						nodeVar10.z = nodeVar11;
						

					}

					

				}

				

			}


		}


	}


	if ( ( nodeVar0 == 0 ) ) {

		nodeVar10 = sqrt( nodeVar10 );
		

	}


	return nodeVar10;

}


fn t_worley_noise_vec3_2 ( a0 : vec2<f32> ) -> vec3<f32> {

	


	return fn106( a0, 1.0, 1 );

}


fn fn108 ( p : vec3<f32>, jitter : f32, metric : i32 ) -> vec3<f32> {

	var nodeVar0 : i32;
	var nodeVar1 : f32;
	var nodeVar2 : vec3<f32>;
	var nodeVar3 : i32;
	var nodeVar4 : i32;
	var nodeVar5 : i32;
	var nodeVar6 : f32;
	var nodeVar8 : f32;
	var nodeVar10 : f32;
	var nodeVar12 : vec3<f32>;
	var nodeVar13 : vec3<f32>;
	var nodeVar14 : f32;

	nodeVar0 = metric;
	nodeVar1 = jitter;
	nodeVar2 = p;
	nodeVar3 = 0;
	nodeVar4 = 0;
	nodeVar5 = 0;
	nodeVar6 = nodeVar2.x;
	nodeVar3 = fn58( nodeVar6 );
	var nodeVar7 : f32 = ( nodeVar6 - f32( nodeVar3 ) );
	nodeVar8 = nodeVar2.y;
	nodeVar4 = fn58( nodeVar8 );
	var nodeVar9 : f32 = ( nodeVar8 - f32( nodeVar4 ) );
	nodeVar10 = nodeVar2.z;
	nodeVar5 = fn58( nodeVar10 );
	var nodeVar11 : f32 = ( nodeVar10 - f32( nodeVar5 ) );
	nodeVar12 = vec3<f32>( nodeVar7, nodeVar9, nodeVar11 );
	nodeVar13 = vec3<f32>( 1000000.0, 1000000.0, 1000000.0 );

	for ( var x : i32 = -1; x <= 1; x ++ ) {


		for ( var y : i32 = -1; y <= 1; y ++ ) {


			for ( var z : i32 = -1; z <= 1; z ++ ) {

				nodeVar14 = fn102( nodeVar12, x, y, z, nodeVar3, nodeVar4, nodeVar5, nodeVar1, nodeVar0 );

				if ( ( nodeVar14 < nodeVar13.x ) ) {

					nodeVar13.z = nodeVar13.y;
					nodeVar13.y = nodeVar13.x;
					nodeVar13.x = nodeVar14;
					

				} else {


					if ( ( nodeVar14 < nodeVar13.y ) ) {

						nodeVar13.z = nodeVar13.y;
						nodeVar13.y = nodeVar14;
						

					} else {


						if ( ( nodeVar14 < nodeVar13.z ) ) {

							nodeVar13.z = nodeVar14;
							

						}

						

					}

					

				}


			}


		}


	}


	if ( ( nodeVar0 == 0 ) ) {

		nodeVar13 = sqrt( nodeVar13 );
		

	}


	return nodeVar13;

}


fn t_worley_noise_vec3_3 ( a0 : vec3<f32> ) -> vec3<f32> {

	


	return fn108( a0, 1.0, 2 );

}


fn fn109 ( p : vec2<f32>, jitter : f32, style : i32, metric : i32 ) -> vec3<f32> {

	var nodeVar0 : i32;
	var nodeVar1 : i32;
	var nodeVar2 : f32;
	var nodeVar3 : vec2<f32>;
	var nodeVar4 : i32;
	var nodeVar5 : i32;
	var nodeVar6 : f32;
	var nodeVar8 : f32;
	var nodeVar10 : vec2<f32>;
	var nodeVar11 : f32;
	var nodeVar12 : vec2<f32>;
	var nodeVar13 : f32;
	var nodeVar14 : vec3<f32>;
	var nodeVar15 : vec2<f32>;
	var nodeVar16 : vec2<f32>;
	var nodeVar17 : vec3<f32>;

	nodeVar0 = metric;
	nodeVar1 = style;
	nodeVar2 = jitter;
	nodeVar3 = p;
	nodeVar4 = 0;
	nodeVar5 = 0;
	nodeVar6 = nodeVar3.x;
	nodeVar4 = fn58( nodeVar6 );
	var nodeVar7 : f32 = ( nodeVar6 - f32( nodeVar4 ) );
	nodeVar8 = nodeVar3.y;
	nodeVar5 = fn58( nodeVar8 );
	var nodeVar9 : f32 = ( nodeVar8 - f32( nodeVar5 ) );
	nodeVar10 = vec2<f32>( nodeVar7, nodeVar9 );
	nodeVar11 = 1000000.0;
	nodeVar12 = vec2<f32>( 0.0, 0.0 );

	for ( var x : i32 = -1; x <= 1; x ++ ) {


		for ( var y : i32 = -1; y <= 1; y ++ ) {

			nodeVar13 = fn101( nodeVar10, x, y, nodeVar4, nodeVar5, nodeVar2, nodeVar0 );
			nodeVar14 = fn92( vec2<f32>( f32( ( nodeVar4 + x ) ), f32( ( nodeVar5 + y ) ) ) );
			nodeVar15 = vec2<f32>( nodeVar14.x, nodeVar14.y );
			nodeVar15 = ( nodeVar15 - vec2<f32>( 0.5 ) );
			nodeVar15 = ( nodeVar15 * vec2<f32>( nodeVar2 ) );
			nodeVar15 = ( nodeVar15 + vec2<f32>( 0.5 ) );
			nodeVar16 = ( ( vec2<f32>( f32( x ), f32( y ) ) + nodeVar15 ) - nodeVar10 );

			if ( ( nodeVar13 < nodeVar11 ) ) {

				nodeVar11 = nodeVar13;
				nodeVar12 = nodeVar16;
				

			}


		}


	}

	nodeVar17 = fn106( nodeVar3, nodeVar2, nodeVar0 );

	if ( ( nodeVar1 == 1 ) ) {

		nodeVar17 = fn92( ( nodeVar12 + nodeVar3 ) );
		

	}


	return nodeVar17;

}


fn t_worley_noise_vec3_style_2 ( a0 : vec2<f32> ) -> vec3<f32> {

	


	return fn109( a0, 1.0, 0, 0 );

}


fn fn110 ( p : vec3<f32>, jitter : f32, style : i32, metric : i32 ) -> vec3<f32> {

	var nodeVar0 : i32;
	var nodeVar1 : i32;
	var nodeVar2 : f32;
	var nodeVar3 : vec3<f32>;
	var nodeVar4 : i32;
	var nodeVar5 : i32;
	var nodeVar6 : i32;
	var nodeVar7 : f32;
	var nodeVar9 : f32;
	var nodeVar11 : f32;
	var nodeVar13 : vec3<f32>;
	var nodeVar14 : f32;
	var nodeVar15 : vec3<f32>;
	var nodeVar16 : f32;
	var nodeVar17 : vec3<f32>;
	var nodeVar18 : vec3<f32>;
	var nodeVar19 : vec3<f32>;

	nodeVar0 = metric;
	nodeVar1 = style;
	nodeVar2 = jitter;
	nodeVar3 = p;
	nodeVar4 = 0;
	nodeVar5 = 0;
	nodeVar6 = 0;
	nodeVar7 = nodeVar3.x;
	nodeVar4 = fn58( nodeVar7 );
	var nodeVar8 : f32 = ( nodeVar7 - f32( nodeVar4 ) );
	nodeVar9 = nodeVar3.y;
	nodeVar5 = fn58( nodeVar9 );
	var nodeVar10 : f32 = ( nodeVar9 - f32( nodeVar5 ) );
	nodeVar11 = nodeVar3.z;
	nodeVar6 = fn58( nodeVar11 );
	var nodeVar12 : f32 = ( nodeVar11 - f32( nodeVar6 ) );
	nodeVar13 = vec3<f32>( nodeVar8, nodeVar10, nodeVar12 );
	nodeVar14 = 1000000.0;
	nodeVar15 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var x : i32 = -1; x <= 1; x ++ ) {


		for ( var y : i32 = -1; y <= 1; y ++ ) {


			for ( var z : i32 = -1; z <= 1; z ++ ) {

				nodeVar16 = fn102( nodeVar13, x, y, z, nodeVar4, nodeVar5, nodeVar6, nodeVar2, nodeVar0 );
				nodeVar17 = fn95( vec3<f32>( f32( ( nodeVar4 + x ) ), f32( ( nodeVar5 + y ) ), f32( ( nodeVar6 + z ) ) ) );
				nodeVar17 = ( nodeVar17 - vec3<f32>( 0.5 ) );
				nodeVar17 = ( nodeVar17 * vec3<f32>( nodeVar2 ) );
				nodeVar17 = ( nodeVar17 + vec3<f32>( 0.5 ) );
				nodeVar18 = ( ( vec3<f32>( f32( x ), f32( y ), f32( z ) ) + nodeVar17 ) - nodeVar13 );

				if ( ( nodeVar16 < nodeVar14 ) ) {

					nodeVar14 = nodeVar16;
					nodeVar15 = nodeVar18;
					

				}


			}


		}


	}

	nodeVar19 = fn108( nodeVar3, nodeVar2, nodeVar0 );

	if ( ( nodeVar1 == 1 ) ) {

		nodeVar19 = fn95( ( nodeVar15 + nodeVar3 ) );
		

	}


	return nodeVar19;

}


fn t_worley_noise_vec3_style_3 ( a0 : vec3<f32> ) -> vec3<f32> {

	


	return fn110( a0, 1.0, 1, 0 );

}


fn fn97 ( p : vec3<f32>, octaves : i32, lacunarity : f32, diminish : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : i32;
	var nodeVar3 : vec3<f32>;
	var nodeVar4 : f32;
	var nodeVar5 : f32;

	nodeVar0 = diminish;
	nodeVar1 = lacunarity;
	nodeVar2 = octaves;
	nodeVar3 = p;
	nodeVar4 = 0.0;
	nodeVar5 = 1.0;

	for ( var i : i32 = 0; i < nodeVar2; i ++ ) {

		nodeVar4 = ( nodeVar4 + ( nodeVar5 * fn84( nodeVar3 ) ) );
		nodeVar5 = ( nodeVar5 * nodeVar0 );
		nodeVar3 = ( nodeVar3 * vec3<f32>( nodeVar1 ) );

	}


	return nodeVar4;

}


fn fn111 ( noiseType : i32, texcoord : vec2<f32>, freq : vec2<f32>, offset : vec2<f32>, jitter : f32, outmin : f32, outmax : f32, clampoutput : f32, octaves : i32, lacunarity : f32, diminish : f32, style : i32 ) -> f32 {

	var nodeVar0 : i32;
	var nodeVar1 : vec2<f32>;
	var nodeVar2 : vec2<f32>;
	var nodeVar3 : vec2<f32>;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : i32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : i32;
	var nodeVar12 : vec2<f32>;
	var nodeVar13 : vec2<f32>;
	var nodeVar14 : f32;
	var nodeVar15 : vec2<f32>;
	var nodeVar16 : vec3<f32>;
	var nodeVar17 : f32;
	var nodeVar18 : f32;
	var nodeVar19 : f32;
	var nodeVar20 : f32;

	nodeVar0 = noiseType;
	nodeVar1 = texcoord;
	nodeVar2 = freq;
	nodeVar3 = offset;
	nodeVar4 = jitter;
	nodeVar5 = outmin;
	nodeVar6 = outmax;
	nodeVar7 = clampoutput;
	nodeVar8 = octaves;
	nodeVar9 = lacunarity;
	nodeVar10 = diminish;
	nodeVar11 = style;
	nodeVar12 = ( nodeVar1 * nodeVar2 );
	nodeVar13 = ( nodeVar12 + nodeVar3 );
	nodeVar14 = ( ( nodeVar4 - 1.0 ) * 90000.0 );
	let nodeConst0 = ( nodeVar14 * 0.017453292519943295 );
	let nodeConst1 = cos( nodeConst0 );
	let nodeConst2 = nodeVar13;
	let nodeConst3 = sin( nodeConst0 );
	nodeVar15 = vec2<f32>( ( ( nodeConst1 * nodeConst2.x ) + ( nodeConst3 * nodeConst2.y ) ), ( ( nodeConst1 * nodeConst2.y ) - ( nodeConst3 * nodeConst2.x ) ) );
	nodeVar16 = vec3<f32>( nodeVar13.x, nodeVar13.y, nodeVar14 );
	nodeVar17 = 0.0;

	if ( ( nodeVar0 == 0 ) ) {

		nodeVar17 = ( ( fn83( nodeVar15 ) * 0.5 ) + 0.5 );
		

	}


	if ( ( nodeVar0 == 1 ) ) {

		nodeVar17 = fn88( nodeVar15 );
		

	}


	if ( ( nodeVar0 == 2 ) ) {

		nodeVar17 = fn104( nodeVar13, nodeVar4, nodeVar11 );
		

	}


	if ( ( nodeVar0 == 3 ) ) {

		nodeVar17 = fn97( nodeVar16, nodeVar8, nodeVar9, nodeVar10 );
		

	}

	nodeVar18 = ( nodeVar5 + ( nodeVar17 * ( nodeVar6 - nodeVar5 ) ) );
	nodeVar19 = clamp( nodeVar18, nodeVar5, nodeVar6 );
	nodeVar20 = nodeVar18;

	if ( ( nodeVar7 == 1.0 ) ) {

		nodeVar20 = nodeVar19;
		

	}


	return nodeVar20;

}


fn t_unifiednoise2d ( a0 : vec2<f32> ) -> f32 {

	


	return fn111( 0, a0, vec2<f32>( 1.0, 1.0 ), vec2<f32>( 0.0, 0.0 ), 1.0, 0.0, 1.0, f32( false ), 1, 2.0, 0.5, 0 );

}


fn fn112 ( noiseType : i32, position : vec3<f32>, freq : vec3<f32>, offset : vec3<f32>, jitter : f32, outmin : f32, outmax : f32, clampoutput : f32, octaves : i32, lacunarity : f32, diminish : f32, style : i32 ) -> f32 {

	var nodeVar0 : i32;
	var nodeVar1 : vec3<f32>;
	var nodeVar2 : vec3<f32>;
	var nodeVar3 : vec3<f32>;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : i32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : i32;
	var nodeVar12 : vec3<f32>;
	var nodeVar13 : vec3<f32>;
	var nodeVar14 : f32;
	var nodeVar15 : vec3<f32>;
	var nodeVar16 : f32;
	var nodeVar17 : f32;
	var nodeVar18 : f32;
	var nodeVar19 : f32;

	nodeVar0 = noiseType;
	nodeVar1 = position;
	nodeVar2 = freq;
	nodeVar3 = offset;
	nodeVar4 = jitter;
	nodeVar5 = outmin;
	nodeVar6 = outmax;
	nodeVar7 = clampoutput;
	nodeVar8 = octaves;
	nodeVar9 = lacunarity;
	nodeVar10 = diminish;
	nodeVar11 = style;
	nodeVar12 = ( nodeVar1 * nodeVar2 );
	nodeVar13 = ( nodeVar12 + nodeVar3 );
	nodeVar14 = ( ( nodeVar4 - 1.0 ) * 90000.0 );
	let nodeConst0 = nodeVar13;
	let nodeConst1 = ( nodeVar14 * 0.017453292519943295 );
	let nodeConst2 = cos( nodeConst1 );
	let nodeConst3 = normalize( vec3<f32>( 0.1, 1.0, 0.0 ) );
	nodeVar15 = ( ( ( nodeConst0 * vec3<f32>( nodeConst2 ) ) + ( cross( nodeConst0, nodeConst3 ) * vec3<f32>( sin( nodeConst1 ) ) ) ) + ( nodeConst3 * vec3<f32>( ( dot( nodeConst3, nodeConst0 ) * ( 1.0 - nodeConst2 ) ) ) ) );
	nodeVar16 = ( ( fn84( nodeVar15 ) * 0.5 ) + 0.5 );

	if ( ( nodeVar0 == 1 ) ) {

		nodeVar16 = fn89( nodeVar15 );
		

	}


	if ( ( nodeVar0 == 2 ) ) {

		nodeVar16 = fn103( nodeVar13, nodeVar4, nodeVar11 );
		

	}


	if ( ( nodeVar0 == 3 ) ) {

		nodeVar16 = fn97( nodeVar15, nodeVar8, nodeVar9, nodeVar10 );
		

	}

	nodeVar17 = ( nodeVar5 + ( nodeVar16 * ( nodeVar6 - nodeVar5 ) ) );
	nodeVar18 = clamp( nodeVar17, nodeVar5, nodeVar6 );
	nodeVar19 = nodeVar17;

	if ( ( nodeVar7 == 1.0 ) ) {

		nodeVar19 = nodeVar18;
		

	}


	return nodeVar19;

}


fn t_unifiednoise3d ( a0 : vec3<f32> ) -> f32 {

	


	return fn112( 2, a0, vec3<f32>( 1.0, 1.0, 1.0 ), vec3<f32>( 0.0, 0.0, 0.0 ), 1.0, 0.0, 1.0, f32( false ), 1, 2.0, 0.5, 0 );

}


fn fn96 ( p : vec2<f32>, octaves : i32, lacunarity : f32, diminish : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : i32;
	var nodeVar3 : vec2<f32>;
	var nodeVar4 : f32;
	var nodeVar5 : f32;

	nodeVar0 = diminish;
	nodeVar1 = lacunarity;
	nodeVar2 = octaves;
	nodeVar3 = p;
	nodeVar4 = 0.0;
	nodeVar5 = 1.0;

	for ( var i : i32 = 0; i < nodeVar2; i ++ ) {

		nodeVar4 = ( nodeVar4 + ( nodeVar5 * fn83( nodeVar3 ) ) );
		nodeVar5 = ( nodeVar5 * nodeVar0 );
		nodeVar3 = ( nodeVar3 * vec2<f32>( nodeVar1 ) );

	}


	return nodeVar4;

}


fn t_fractal_noise_float_2d ( a0 : vec2<f32> ) -> f32 {

	


	return ( fn96( a0, 3, 2.0, 0.5 ) * 1.0 );

}


fn t_fractal_noise_float ( a0 : vec3<f32> ) -> f32 {

	


	return ( fn97( a0, 3, 2.0, 0.5 ) * 1.0 );

}


fn fn99 ( p : vec3<f32>, octaves : i32, lacunarity : f32, diminish : f32 ) -> vec2<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : i32;
	var nodeVar3 : vec3<f32>;

	nodeVar0 = diminish;
	nodeVar1 = lacunarity;
	nodeVar2 = octaves;
	nodeVar3 = p;

	return vec2<f32>( fn97( nodeVar3, nodeVar2, nodeVar1, nodeVar0 ), fn97( ( nodeVar3 + vec3<f32>( f32( 19 ), f32( 193 ), f32( 17 ) ) ), nodeVar2, nodeVar1, nodeVar0 ) );

}


fn t_fractal_noise_vec2 ( a0 : vec3<f32> ) -> vec2<f32> {

	


	return ( fn99( a0, 3, 2.0, 0.5 ) * vec2<f32>( 1.0 ) );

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


fn t_fractal_noise_vec3 ( a0 : vec3<f32> ) -> vec3<f32> {

	


	return ( fn98( a0, 3, 2.0, 0.5 ) * vec3<f32>( 1.0 ) );

}


fn fn100 ( p : vec3<f32>, octaves : i32, lacunarity : f32, diminish : f32 ) -> vec4<f32> {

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
	nodeVar4 = fn98( nodeVar3, nodeVar2, nodeVar1, nodeVar0 );
	nodeVar5 = fn97( ( nodeVar3 + vec3<f32>( f32( 19 ), f32( 193 ), f32( 17 ) ) ), nodeVar2, nodeVar1, nodeVar0 );

	return vec4<f32>( nodeVar4, nodeVar5 );

}


fn t_fractal_noise_vec4 ( a0 : vec3<f32> ) -> vec4<f32> {

	


	return ( fn100( a0, 4, 2.5, 0.25 ) * vec4<f32>( 2.0 ) );

}


fn fn113 ( hsv : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : f32;

	nodeVar0 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( hsv.y < 0.0001 ) ) {

		nodeVar0 = vec3<f32>( hsv.z, hsv.z, hsv.z );
		

	} else {

		nodeVar1 = ( ( hsv.x - floor( hsv.x ) ) * 6.0 );
		let nodeConst0 = i32( trunc( nodeVar1 ) );

		if ( ( nodeConst0 == 0 ) ) {

			let nodeConst1 = ( nodeVar1 - f32( nodeConst0 ) );
			let nodeConst2 = ( hsv.z * ( 1.0 - ( hsv.y * ( 1.0 - nodeConst1 ) ) ) );
			let nodeConst3 = ( hsv.z * ( 1.0 - hsv.y ) );
			nodeVar0 = vec3<f32>( hsv.z, nodeConst2, nodeConst3 );
			

		} else {


			if ( ( nodeConst0 == 1 ) ) {

				let nodeConst1 = ( nodeVar1 - f32( nodeConst0 ) );
				let nodeConst4 = ( hsv.z * ( 1.0 - ( hsv.y * nodeConst1 ) ) );
				let nodeConst3 = ( hsv.z * ( 1.0 - hsv.y ) );
				nodeVar0 = vec3<f32>( nodeConst4, hsv.z, nodeConst3 );
				

			} else {


				if ( ( nodeConst0 == 2 ) ) {

					let nodeConst3 = ( hsv.z * ( 1.0 - hsv.y ) );
					let nodeConst1 = ( nodeVar1 - f32( nodeConst0 ) );
					let nodeConst2 = ( hsv.z * ( 1.0 - ( hsv.y * ( 1.0 - nodeConst1 ) ) ) );
					nodeVar0 = vec3<f32>( nodeConst3, hsv.z, nodeConst2 );
					

				} else {


					if ( ( nodeConst0 == 3 ) ) {

						let nodeConst3 = ( hsv.z * ( 1.0 - hsv.y ) );
						let nodeConst1 = ( nodeVar1 - f32( nodeConst0 ) );
						let nodeConst4 = ( hsv.z * ( 1.0 - ( hsv.y * nodeConst1 ) ) );
						nodeVar0 = vec3<f32>( nodeConst3, nodeConst4, hsv.z );
						

					} else {


						if ( ( nodeConst0 == 4 ) ) {

							let nodeConst1 = ( nodeVar1 - f32( nodeConst0 ) );
							let nodeConst2 = ( hsv.z * ( 1.0 - ( hsv.y * ( 1.0 - nodeConst1 ) ) ) );
							let nodeConst3 = ( hsv.z * ( 1.0 - hsv.y ) );
							nodeVar0 = vec3<f32>( nodeConst2, nodeConst3, hsv.z );
							

						} else {

							let nodeConst3 = ( hsv.z * ( 1.0 - hsv.y ) );
							let nodeConst1 = ( nodeVar1 - f32( nodeConst0 ) );
							let nodeConst4 = ( hsv.z * ( 1.0 - ( hsv.y * nodeConst1 ) ) );
							nodeVar0 = vec3<f32>( hsv.z, nodeConst3, nodeConst4 );
							

						}

						

					}

					

				}

				

			}

			

		}

		

	}


	return nodeVar0;

}


fn t_hsvtorgb ( a0 : vec3<f32> ) -> vec3<f32> {

	


	return fn113( a0 );

}


fn fn114 ( c : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;

	nodeVar0 = c;
	nodeVar1 = nodeVar0.x;
	nodeVar2 = nodeVar0.y;
	nodeVar3 = nodeVar0.z;
	nodeVar4 = min( nodeVar1, min( nodeVar2, nodeVar3 ) );
	nodeVar5 = max( nodeVar1, max( nodeVar2, nodeVar3 ) );
	nodeVar6 = ( nodeVar5 - nodeVar4 );
	nodeVar7 = 0.0;
	nodeVar8 = 0.0;
	nodeVar9 = 0.0;
	nodeVar9 = nodeVar5;

	if ( ( nodeVar5 > 0.0 ) ) {

		nodeVar8 = ( nodeVar6 / nodeVar5 );
		

	} else {

		nodeVar8 = 0.0;
		

	}


	if ( ( nodeVar8 <= 0.0 ) ) {

		nodeVar7 = 0.0;
		

	} else {


		if ( ( nodeVar1 >= nodeVar5 ) ) {

			nodeVar7 = ( ( nodeVar2 - nodeVar3 ) / nodeVar6 );
			

		} else {


			if ( ( nodeVar2 >= nodeVar5 ) ) {

				nodeVar7 = ( 2.0 + ( ( nodeVar3 - nodeVar1 ) / nodeVar6 ) );
				

			} else {

				nodeVar7 = ( 4.0 + ( ( nodeVar1 - nodeVar2 ) / nodeVar6 ) );
				

			}

			

		}

		nodeVar7 = ( nodeVar7 * 0.16666666666666666 );

		if ( ( nodeVar7 < 0.0 ) ) {

			nodeVar7 = ( nodeVar7 + 1.0 );
			

		}

		

	}


	return vec3<f32>( nodeVar7, nodeVar8, nodeVar9 );

}


fn t_rgbtohsv ( a0 : vec3<f32> ) -> vec3<f32> {

	


	return fn114( a0 );

}


fn fn115 ( color : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : vec3<bool>;
	var nodeVar2 : vec3<f32>;
	var nodeVar3 : vec3<f32>;

	nodeVar0 = color;
	nodeVar1 = ( nodeVar0 > vec3<f32>( 0.04045, 0.04045, 0.04045 ) );
	nodeVar2 = ( nodeVar0 / vec3<f32>( 12.92 ) );
	nodeVar3 = pow( ( max( ( nodeVar0 + vec3<f32>( 0.055, 0.055, 0.055 ) ), vec3<f32>( 0.0, 0.0, 0.0 ) ) / vec3<f32>( 1.055 ) ), vec3<f32>( 2.4, 2.4, 2.4 ) );

	return mix( nodeVar2, nodeVar3, vec3<f32>( nodeVar1 ) );

}


fn t_srgb_texture_to_lin_rec709 ( a0 : vec3<f32> ) -> vec3<f32> {

	


	return fn115( a0 );

}


fn t_rotate2d ( a0 : vec2<f32>, a1 : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( a1 * 0.017453292519943295 );
	let nodeConst1 = cos( nodeConst0 );
	let nodeConst2 = a0;
	let nodeConst3 = sin( nodeConst0 );

	return vec2<f32>( ( ( nodeConst1 * nodeConst2.x ) + ( nodeConst3 * nodeConst2.y ) ), ( ( nodeConst1 * nodeConst2.y ) - ( nodeConst3 * nodeConst2.x ) ) );

}


fn t_rotate3d ( a0 : vec3<f32>, a1 : f32 ) -> vec3<f32> {

	

	let nodeConst0 = a0;
	let nodeConst1 = ( a1 * 0.017453292519943295 );
	let nodeConst2 = cos( nodeConst1 );
	let nodeConst3 = normalize( vec3<f32>( 0.0, 1.0, 0.0 ) );

	return ( ( ( nodeConst0 * vec3<f32>( nodeConst2 ) ) + ( cross( nodeConst0, nodeConst3 ) * vec3<f32>( sin( nodeConst1 ) ) ) ) + ( nodeConst3 * vec3<f32>( ( dot( nodeConst3, nodeConst0 ) * ( 1.0 - nodeConst2 ) ) ) ) );

}


fn t_rotate3d_axis ( a0 : vec3<f32>, a1 : f32 ) -> vec3<f32> {

	

	let nodeConst0 = a0;
	let nodeConst1 = ( a1 * 0.017453292519943295 );
	let nodeConst2 = cos( nodeConst1 );
	let nodeConst3 = normalize( vec3<f32>( 1.0, 0.0, 0.0 ) );

	return ( ( ( nodeConst0 * vec3<f32>( nodeConst2 ) ) + ( cross( nodeConst0, nodeConst3 ) * vec3<f32>( sin( nodeConst1 ) ) ) ) + ( nodeConst3 * vec3<f32>( ( dot( nodeConst3, nodeConst0 ) * ( 1.0 - nodeConst2 ) ) ) ) );

}


fn t_aastep ( a0 : f32, a1 : f32 ) -> f32 {

	

	let nodeConst0 = a0;
	let nodeConst1 = a1;
	let nodeConst2 = ( length( vec2<f32>( dpdx( nodeConst1 ), - dpdy( nodeConst1 ) ) ) * 0.7071067811865476 );

	return smoothstep( ( nodeConst0 - nodeConst2 ), ( nodeConst0 + nodeConst2 ), nodeConst1 );

}


fn t_ramplr ( a0 : vec3<f32>, a1 : vec3<f32>, a2 : vec2<f32> ) -> vec3<f32> {

	


	return mix( a0, a1, clamp( a2.x, 0.0, 1.0 ) );

}


fn t_ramptb ( a0 : vec3<f32>, a1 : vec3<f32> ) -> vec3<f32> {

	


	return mix( a0, a1, clamp( nodeVarying0.y, 0.0, 1.0 ) );

}


fn t_ramp4 ( a0 : vec3<f32>, a1 : vec3<f32>, a2 : vec3<f32>, a3 : vec3<f32>, a4 : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = clamp( a4.x, 0.0, 1.0 );

	return mix( mix( a2, a3, nodeConst0 ), mix( a0, a1, nodeConst0 ), clamp( a4.y, 0.0, 1.0 ) );

}


fn t_splitlr ( a0 : vec3<f32>, a1 : vec3<f32>, a2 : f32, a3 : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = a2;
	let nodeConst1 = a3.x;
	let nodeConst2 = ( length( vec2<f32>( dpdx( nodeConst1 ), - dpdy( nodeConst1 ) ) ) * 0.7071067811865476 );

	return mix( a0, a1, smoothstep( ( nodeConst0 - nodeConst2 ), ( nodeConst0 + nodeConst2 ), nodeConst1 ) );

}


fn t_splittb ( a0 : vec3<f32>, a1 : vec3<f32>, a2 : f32 ) -> vec3<f32> {

	

	let nodeConst0 = a2;
	let nodeConst1 = nodeVarying0.y;
	let nodeConst2 = ( length( vec2<f32>( dpdx( nodeConst1 ), - dpdy( nodeConst1 ) ) ) * 0.7071067811865476 );

	return mix( a0, a1, smoothstep( ( nodeConst0 - nodeConst2 ), ( nodeConst0 + nodeConst2 ), nodeConst1 ) );

}


fn t_transform_uv ( a0 : f32, a1 : f32, a2 : vec2<f32> ) -> vec2<f32> {

	


	return ( ( a2 * vec2<f32>( a0 ) ) + vec2<f32>( a1 ) );

}


fn t_transform_uv_default (  ) -> vec2<f32> {

	


	return ( ( nodeVarying0 * vec2<f32>( 1.0 ) ) + vec2<f32>( 0.0 ) );

}


fn t_safepower ( a0 : f32, a1 : f32 ) -> f32 {

	

	let nodeConst0 = a0;

	return ( pow( abs( nodeConst0 ), a1 ) * sign( nodeConst0 ) );

}


fn t_contrast ( a0 : f32 ) -> f32 {

	


	return ( ( ( a0 - 0.5 ) * 1.0 ) + 0.5 );

}


fn t_contrast_args ( a0 : f32, a1 : f32, a2 : f32 ) -> f32 {

	


	return ( ( ( a0 - a2 ) * a1 ) + a2 );

}


fn t_smoothstep ( a0 : f32, a1 : f32, a2 : f32 ) -> f32 {

	

	let nodeConst0 = clamp( ( ( a0 - a1 ) / max( abs( ( a2 - a1 ) ), 0.000001 ) ), 0.0, 1.0 );

	return mix( ( ( nodeConst0 * nodeConst0 ) * ( 3.0 - ( 2.0 * nodeConst0 ) ) ), step( a2, a0 ), step( a2, a1 ) );

}


fn t_add ( a0 : vec3<f32>, a1 : vec3<f32> ) -> vec3<f32> {

	


	return ( a0 + a1 );

}


fn t_subtract ( a0 : vec3<f32>, a1 : vec3<f32> ) -> vec3<f32> {

	


	return ( a0 - a1 );

}


fn t_multiply ( a0 : vec3<f32>, a1 : f32 ) -> vec3<f32> {

	


	return ( a0 * vec3<f32>( a1 ) );

}


fn t_divide ( a0 : vec3<f32>, a1 : f32 ) -> vec3<f32> {

	


	return ( a0 / vec3<f32>( a1 ) );

}


fn t_modulo ( a0 : vec3<f32>, a1 : f32 ) -> vec3<f32> {

	


	return ( a0 - ( vec3<f32>( a1 ) * floor( ( a0 / vec3<f32>( a1 ) ) ) ) );

}


fn t_modulo_default ( a0 : f32 ) -> f32 {

	


	return ( a0 - ( 1.0 * floor( ( a0 / 1.0 ) ) ) );

}


fn t_power ( a0 : f32, a1 : f32 ) -> f32 {

	


	return pow( a0, a1 );

}


fn t_atan2 ( a0 : f32, a1 : f32 ) -> f32 {

	


	return atan2( a0, a1 );

}


fn t_timer (  ) -> f32 {

	


	return render.nodeUniform0;

}


fn t_invert ( a0 : f32 ) -> f32 {

	


	return ( 1.0 - a0 );

}


fn t_ifgreater ( a0 : f32, a1 : f32, a2 : vec3<f32>, a3 : vec3<f32> ) -> vec3<f32> {

	


	return mix( a3, a2, f32( ( a0 > a1 ) ) );

}


fn t_ifgreatereq ( a0 : f32, a1 : f32, a2 : vec3<f32>, a3 : vec3<f32> ) -> vec3<f32> {

	


	return mix( a3, a2, f32( ( a0 >= a1 ) ) );

}


fn t_ifequal ( a0 : f32, a1 : f32, a2 : f32, a3 : f32 ) -> f32 {

	


	return mix( a3, a2, f32( ( a0 == a1 ) ) );

}


fn t_separate ( a0 : vec3<f32> ) -> f32 {

	


	return ( ( a0[ 1u ] + a0[ 2u ] ) + a0.x );

}


fn t_place2d ( a0 : vec2<f32>, a1 : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( a1 * 0.017453292519943295 );
	let nodeConst1 = cos( nodeConst0 );
	let nodeConst2 = ( a0 - vec2<f32>( 0.5, 0.5 ) );
	let nodeConst3 = ( nodeConst2 / vec2<f32>( 2.0, 3.0 ) );
	let nodeConst4 = sin( nodeConst0 );
	let nodeConst5 = ( a1 * 0.017453292519943295 );
	let nodeConst6 = cos( nodeConst5 );
	let nodeConst7 = ( nodeConst2 - vec2<f32>( 0.25, 0.0 ) );
	let nodeConst8 = sin( nodeConst5 );

	return mix( ( ( vec2<f32>( ( ( nodeConst1 * nodeConst3.x ) + ( nodeConst4 * nodeConst3.y ) ), ( ( nodeConst1 * nodeConst3.y ) - ( nodeConst4 * nodeConst3.x ) ) ) - vec2<f32>( 0.25, 0.0 ) ) + vec2<f32>( 0.5, 0.5 ) ), ( ( vec2<f32>( ( ( nodeConst6 * nodeConst7.x ) + ( nodeConst8 * nodeConst7.y ) ), ( ( nodeConst6 * nodeConst7.y ) - ( nodeConst8 * nodeConst7.x ) ) ) / vec2<f32>( 2.0, 3.0 ) ) + vec2<f32>( 0.5, 0.5 ) ), step( 0.5, 0.0 ) );

}


fn t_place2d_trs ( a0 : vec2<f32>, a1 : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( a1 * 0.017453292519943295 );
	let nodeConst1 = cos( nodeConst0 );
	let nodeConst2 = ( ( a0 - vec2<f32>( 0.5, 0.5 ) ) - vec2<f32>( 0.25, 0.0 ) );
	let nodeConst3 = sin( nodeConst0 );

	return ( ( vec2<f32>( ( ( nodeConst1 * nodeConst2.x ) + ( nodeConst3 * nodeConst2.y ) ), ( ( nodeConst1 * nodeConst2.y ) - ( nodeConst3 * nodeConst2.x ) ) ) / vec2<f32>( 2.0, 3.0 ) ) + vec2<f32>( 0.5, 0.5 ) );

}


fn t_heighttonormal ( a0 : f32, a1 : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = a1;
	let nodeConst1 = vec2<f32>( dpdx( nodeConst0.x ), - dpdy( nodeConst0.x ) );
	let nodeConst2 = vec2<f32>( dpdx( nodeConst0.y ), - dpdy( nodeConst0.y ) );
	let nodeConst3 = a0;
	let nodeConst4 = ( ( vec2<f32>( dpdx( nodeConst3 ), - dpdy( nodeConst3 ) ) * vec2<f32>( 2.0 ) ) * vec2<f32>( 0.0625 ) );
	let nodeConst5 = cross( vec3<f32>( nodeConst1.x, nodeConst2.x, nodeConst4.x ), vec3<f32>( nodeConst1.y, nodeConst2.y, nodeConst4.y ) );
	let nodeConst6 = mix( nodeConst5, vec3<f32>( 0.0, 0.0, 1.0 ), f32( ( dot( nodeConst5, nodeConst5 ) < 1e-12 ) ) );

	return ( ( normalize( mix( nodeConst6, ( nodeConst6 * vec3<f32>( -1.0 ) ), f32( ( nodeConst6.z < 0.0 ) ) ) ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 0.5 ) );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32>,
	@location( 1 ) positionLocal : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( vec3<f32>( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( ( 0.0 + t_noise_float_2( nodeVarying0 ) ) + t_noise_float_3( positionLocal ) ) + t_noise_vec3_2( nodeVarying0 ).x ) + t_noise_vec3_3( positionLocal ).x ) + t_noise_vec4_2( nodeVarying0 ).x ) + t_noise_vec4_3( positionLocal ).x ) + t_cell_noise_float_2( nodeVarying0 ) ) + t_cell_noise_float_3( positionLocal ) ) + t_cell_noise_vec3_2( nodeVarying0 ).x ) + t_cell_noise_vec3_3( positionLocal ).x ) + t_worley_noise_float_2( nodeVarying0 ) ) + t_worley_noise_float_3( positionLocal ) ) + t_worley_noise_float_2d( nodeVarying0 ) ) + t_worley_noise_float_3d( positionLocal ) ) + t_worley_noise_vec2_2( nodeVarying0 ).x ) + t_worley_noise_vec2_3( positionLocal ).x ) + t_worley_noise_vec3_2( nodeVarying0 ).x ) + t_worley_noise_vec3_3( positionLocal ).x ) + t_worley_noise_vec3_style_2( nodeVarying0 ).x ) + t_worley_noise_vec3_style_3( positionLocal ).x ) + t_unifiednoise2d( nodeVarying0 ) ) + t_unifiednoise3d( positionLocal ) ) + t_fractal_noise_float_2d( nodeVarying0 ) ) + t_fractal_noise_float( positionLocal ) ) + t_fractal_noise_vec2( positionLocal ).x ) + t_fractal_noise_vec3( positionLocal ).x ) + t_fractal_noise_vec4( positionLocal ).x ) + t_hsvtorgb( positionLocal ).x ) + t_rgbtohsv( positionLocal ).x ) + t_srgb_texture_to_lin_rec709( positionLocal ).x ) + t_rotate2d( nodeVarying0, positionLocal.x ).x ) + t_rotate3d( positionLocal, positionLocal.x ).x ) + t_rotate3d_axis( positionLocal, positionLocal.x ).x ) + t_aastep( positionLocal.x, positionLocal.x ) ) + t_ramplr( positionLocal, positionLocal, nodeVarying0 ).x ) + t_ramptb( positionLocal, positionLocal ).x ) + t_ramp4( positionLocal, positionLocal, positionLocal, positionLocal, nodeVarying0 ).x ) + t_splitlr( positionLocal, positionLocal, positionLocal.x, nodeVarying0 ).x ) + t_splittb( positionLocal, positionLocal, positionLocal.x ).x ) + t_transform_uv( positionLocal.x, positionLocal.x, nodeVarying0 ).x ) + t_transform_uv_default(  ).x ) + t_safepower( positionLocal.x, positionLocal.x ) ) + t_contrast( positionLocal.x ) ) + t_contrast_args( positionLocal.x, positionLocal.x, positionLocal.x ) ) + t_smoothstep( positionLocal.x, positionLocal.x, positionLocal.x ) ) + t_add( positionLocal, positionLocal ).x ) + t_subtract( positionLocal, positionLocal ).x ) + t_multiply( positionLocal, positionLocal.x ).x ) + t_divide( positionLocal, positionLocal.x ).x ) + t_modulo( positionLocal, positionLocal.x ).x ) + t_modulo_default( positionLocal.x ) ) + t_power( positionLocal.x, positionLocal.x ) ) + t_atan2( positionLocal.x, positionLocal.x ) ) + t_timer(  ) ) + t_invert( positionLocal.x ) ) + t_ifgreater( positionLocal.x, positionLocal.x, positionLocal, positionLocal ).x ) + t_ifgreatereq( positionLocal.x, positionLocal.x, positionLocal, positionLocal ).x ) + t_ifequal( positionLocal.x, positionLocal.x, positionLocal.x, positionLocal.x ) ) + t_separate( positionLocal ) ) + t_place2d( nodeVarying0, positionLocal.x ).x ) + t_place2d_trs( nodeVarying0, positionLocal.x ).x ) + t_heighttonormal( positionLocal.x, nodeVarying0 ).x ) * 0.001 ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
