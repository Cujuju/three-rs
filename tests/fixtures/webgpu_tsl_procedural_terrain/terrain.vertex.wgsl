// Three.js r188 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : vec2<f32>,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : vec3<f32>,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : vec3<f32>,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : vec3<f32>,
	nodeUniform15 : f32,
	nodeUniform18 : mat3x3<f32>,
	nodeUniform20 : mat4x4<f32>,
	nodeUniform32 : mat4x4<f32>,
	nodeUniform34 : f32,
	nodeUniform35 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraWorldMatrix : mat4x4<f32>,
	nodeUniform23 : vec3<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform22 : vec3<f32>,
	nodeUniform24 : mat4x4<f32>,
	nodeUniform25 : f32,
	nodeUniform26 : f32,
	nodeUniform28 : f32,
	nodeUniform29 : vec2<f32>,
	nodeUniform30 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying1 : vec3<f32>,
	@location( 1 ) nodeVarying2 : vec3<f32>,
	@location( 2 ) v_positionViewDirection : vec3<f32>,
	@location( 3 ) v_positionWorld : vec3<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : vec2<f32>;
var<private> nodeVar8 : f32;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> v_positionView : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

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




@vertex
fn main( @location( 0 ) position : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	nodeVar0 = ( positionLocal + vec3<f32>( object.nodeUniform0, 0.0, 0.0 ) );
	nodeVar1 = ( positionLocal + vec3<f32>( 0.0, 0.0, ( - object.nodeUniform0 ) ) );
	nodeVar2 = positionLocal;
	nodeVar3 = ( positionLocal.xz + object.nodeUniform1 );
	nodeVar3 = ( nodeVar3 + vec2<f32>( ( ( ( fn83( ( ( nodeVar3 * vec2<f32>( object.nodeUniform2 ) ) * vec2<f32>( object.nodeUniform3 ) ) ) * 1.0 ) + 0.0 ) * object.nodeUniform4 ) ) );
	nodeVar4 = 0.0;

	for ( var i : f32 = 1.0; i <= object.nodeUniform5; i += 1. ) {

		nodeVar4 = ( nodeVar4 + ( ( ( fn83( ( ( ( nodeVar3 * vec2<f32>( object.nodeUniform2 ) ) * vec2<f32>( ( i * 2.0 ) ) ) + vec2<f32>( ( i * 987.0 ) ) ) ) * 1.0 ) + 0.0 ) / ( ( i + 1.0 ) * 2.0 ) ) );

	}

	nodeVar4 = ( ( pow( abs( nodeVar4 ), 2.0 ) * sign( nodeVar4 ) ) * object.nodeUniform6 );
	nodeVar2.y = ( nodeVar2.y + nodeVar4 );
	nodeVar5 = ( nodeVar0.xz + object.nodeUniform1 );
	nodeVar5 = ( nodeVar5 + vec2<f32>( ( ( ( fn83( ( ( nodeVar5 * vec2<f32>( object.nodeUniform2 ) ) * vec2<f32>( object.nodeUniform3 ) ) ) * 1.0 ) + 0.0 ) * object.nodeUniform4 ) ) );
	nodeVar6 = 0.0;

	for ( var i : f32 = 1.0; i <= object.nodeUniform5; i += 1. ) {

		nodeVar6 = ( nodeVar6 + ( ( ( fn83( ( ( ( nodeVar5 * vec2<f32>( object.nodeUniform2 ) ) * vec2<f32>( ( i * 2.0 ) ) ) + vec2<f32>( ( i * 987.0 ) ) ) ) * 1.0 ) + 0.0 ) / ( ( i + 1.0 ) * 2.0 ) ) );

	}

	nodeVar6 = ( ( pow( abs( nodeVar6 ), 2.0 ) * sign( nodeVar6 ) ) * object.nodeUniform6 );
	nodeVar0.y = ( nodeVar0.y + nodeVar6 );
	nodeVar7 = ( nodeVar1.xz + object.nodeUniform1 );
	nodeVar7 = ( nodeVar7 + vec2<f32>( ( ( ( fn83( ( ( nodeVar7 * vec2<f32>( object.nodeUniform2 ) ) * vec2<f32>( object.nodeUniform3 ) ) ) * 1.0 ) + 0.0 ) * object.nodeUniform4 ) ) );
	nodeVar8 = 0.0;

	for ( var i : f32 = 1.0; i <= object.nodeUniform5; i += 1. ) {

		nodeVar8 = ( nodeVar8 + ( ( ( fn83( ( ( ( nodeVar7 * vec2<f32>( object.nodeUniform2 ) ) * vec2<f32>( ( i * 2.0 ) ) ) + vec2<f32>( ( i * 987.0 ) ) ) ) * 1.0 ) + 0.0 ) / ( ( i + 1.0 ) * 2.0 ) ) );

	}

	nodeVar8 = ( ( pow( abs( nodeVar8 ), 2.0 ) * sign( nodeVar8 ) ) * object.nodeUniform6 );
	nodeVar1.y = ( nodeVar1.y + nodeVar8 );
	varyings.nodeVarying2 = vec3<f32>( 0.0, 0.0, 0.0 );
	varyings.nodeVarying2 = cross( normalize( ( nodeVar0 - nodeVar2 ) ), normalize( ( nodeVar1 - nodeVar2 ) ) );
	varyings.nodeVarying1 = vec3<f32>( 0.0, 0.0, 0.0 );
	varyings.nodeVarying1 = ( nodeVar2 + vec3<f32>( object.nodeUniform1.x, 0.0, object.nodeUniform1.y ) );
	positionLocal = nodeVar2;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform20 );
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	varyings.v_positionViewDirection = ( - v_positionView );
	varyings.v_positionWorld = ( object.nodeUniform20 * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
