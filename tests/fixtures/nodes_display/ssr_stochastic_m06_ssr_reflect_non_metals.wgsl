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
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_depth_2d;
@binding( 2 ) @group( 0 ) var nodeUniform2 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform9_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform9 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : vec2<f32>,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec2<u32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : vec2<u32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : bool;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : bool;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec3<f32>;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : bool;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : vec3<f32>;
var<private> nodeVar30 : vec3<f32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn23 ( encoded : vec2<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;

	nodeVar0 = vec3<f32>( encoded, ( ( 1.0 - abs( encoded.x ) ) - abs( encoded.y ) ) );
	nodeVar1 = max( ( - nodeVar0.z ), 0.0 );

	if ( ( nodeVar0.x >= 0.0 ) ) {

		nodeVar2 = ( - nodeVar1 );

	} else {

		nodeVar2 = nodeVar1;

	}

	nodeVar0.x = ( nodeVar0.x + nodeVar2 );

	if ( ( nodeVar0.y >= 0.0 ) ) {

		nodeVar3 = ( - nodeVar1 );

	} else {

		nodeVar3 = nodeVar1;

	}

	nodeVar0.y = ( nodeVar0.y + nodeVar3 );

	return normalize( nodeVar0 );

}


fn fn31 ( clipPosition : vec4<f32> ) -> vec2<f32> {

	var nodeVar0 : vec2<f32>;

	nodeVar0 = ( ( ( clipPosition.xy / vec2<f32>( clipPosition.w ) ) * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) );

	return vec2<f32>( nodeVar0.x, ( 1.0 - nodeVar0.y ) );

}


fn fn32 ( viewPosition : vec3<f32>, projectionMatrix : mat4x4<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( projectionMatrix * vec4<f32>( viewPosition, 1.0 ) );

	return vec3<f32>( fn31( nodeConst0 ), ( nodeConst0.z / nodeConst0.w ) );

}


fn fn29 ( depth : f32, referenceDepth : f32 ) -> bool {

	


	return ( depth < referenceDepth );

}


fn fn147 ( point : vec3<f32>, linePointA : vec3<f32>, linePointB : vec3<f32> ) -> f32 {

	


	return ( length( cross( ( point - linePointA ), ( point - linePointB ) ) ) / length( ( linePointB - linePointA ) ) );

}


fn fn148 ( point : vec3<f32>, planePoint : vec3<f32>, planeNormal : vec3<f32> ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = ( - ( ( ( planeNormal.x * planePoint.x ) + ( planeNormal.y * planePoint.y ) ) + ( planeNormal.z * planePoint.z ) ) );

	return ( ( ( ( planeNormal.x * point.x ) + ( planeNormal.y * point.y ) ) + ( planeNormal.z * point.z ) ) + nodeVar0 );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	nodeVar0 = ( ( floor( ( nodeVarying0 * nodeConst0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst0 );
	nodeVar2 = textureDimensions( nodeUniform0, u32( 0 ) );
	nodeVar1 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVar0 ) * vec2<f32>( nodeVar2 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar2 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	nodeVar3 = nodeVar1;

	if ( ( nodeVar3 >= 1.0 ) ) {

		discard;
		

	}

	let nodeConst1 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVar0.x, ( 1.0 - nodeVar0.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar3 ), 1.0 ) );
	nodeVar4 = ( nodeConst1.xyz / vec3<f32>( nodeConst1.w ) );
	nodeVar6 = textureDimensions( nodeUniform2, u32( 0 ) );
	nodeVar5 = textureLoad( nodeUniform2, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar6 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar6 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).xy;
	nodeVar7 = fn23( nodeVar5 );
	nodeVar8 = normalize( nodeVar4 );
	nodeVar9 = normalize( reflect( nodeVar8, nodeVar7 ) );
	nodeVar10 = ( object.nodeUniform3 / max( dot( ( - nodeVar8 ), nodeVar7 ), 0.0001 ) );
	nodeVar11 = ( nodeVar4 + ( nodeVar9 * vec3<f32>( nodeVar10 ) ) );

	if ( ( nodeVar11.z > ( - object.nodeUniform4 ) ) ) {

		nodeVar11 = ( nodeVar4 + ( nodeVar9 * vec3<f32>( ( ( ( - object.nodeUniform4 ) - nodeVar4.z ) / nodeVar9.z ) ) ) );
		

	}

	let nodeConst2 = vec3<f32>( nodeVar0, nodeVar3 );
	let nodeConst3 = fn32( nodeVar11, object.nodeUniform5 );
	let nodeConst4 = ( nodeConst3.xy - nodeVar0 );

	if ( ( nodeConst4.x >= 0.0 ) ) {

		nodeVar12 = ( 1.0 - nodeVar0.x );

	} else {

		nodeVar12 = nodeVar0.x;

	}


	if ( ( nodeConst4.y >= 0.0 ) ) {

		nodeVar13 = ( 1.0 - nodeVar0.y );

	} else {

		nodeVar13 = nodeVar0.y;

	}

	let nodeConst5 = ( vec2<f32>( nodeVar12, nodeVar13 ) / max( abs( nodeConst4 ), vec2<f32>( 1e-9 ) ) );
	let nodeConst6 = mix( nodeConst2, nodeConst3, min( min( nodeConst5.x, nodeConst5.y ), 1.0 ) );
	let nodeConst7 = abs( ( ( nodeConst6.xy - nodeVar0 ) * object.nodeUniform6 ) );
	let nodeConst8 = max( trunc( ( max( nodeConst7.x, nodeConst7.y ) * clamp( object.nodeUniform7, 0.0, 1.0 ) ) ), 1.0 );
	let nodeConst9 = i32( nodeConst8 );
	nodeVar14 = vec2<f32>( ( 1.0 / object.nodeUniform6.x ), 0.0 );
	nodeVar15 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	let nodeConst10 = ( nodeConst6 - nodeConst2 );
	nodeVar16 = false;
	nodeVar17 = vec2<f32>( 0.0, 0.0 );
	nodeVar18 = 0.0;
	nodeVar19 = 0.0;
	nodeVar20 = true;

	for ( var i : i32 = 0; i < ( nodeConst9 - 1 ); i ++ ) {

		let nodeConst11 = ( ( f32( i ) + 1.0 ) / f32( nodeConst9 ) );
		let nodeConst12 = ( nodeConst2.xy + ( nodeConst10.xy * vec2<f32>( nodeConst11 ) ) );

		if ( ( ( ( nodeConst11 > 1.0 ) || any( ( nodeConst12 < vec2<f32>( 0.0, 0.0 ) ) ) ) || any( ( nodeConst12 > vec2<f32>( 1.0, 1.0 ) ) ) ) ) {

			break;
			

		}

		nodeVar21 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst12 ) * vec2<f32>( nodeVar2 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar2 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		let nodeConst13 = nodeVar21;
		let nodeConst14 = fn29( ( nodeConst2.z + ( nodeConst10.z * nodeConst11 ) ), nodeConst13 );
		let nodeConst15 = nodeVar19;
		let nodeConst16 = nodeVar20;
		nodeVar19 = nodeConst11;
		nodeVar20 = nodeConst14;
		let nodeConst17 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst12.x, ( 1.0 - nodeConst12.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst13 ), 1.0 ) );
		let nodeConst18 = ( nodeConst17.xyz / vec3<f32>( nodeConst17.w ) );
		let nodeConst19 = ( nodeConst12 + nodeVar14 );
		let nodeConst20 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst19.x, ( 1.0 - nodeConst19.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst13 ), 1.0 ) );
		nodeVar22 = textureLoad( nodeUniform2, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst12 ) * vec2<f32>( nodeVar6 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar6 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).xy;

		if ( ( ( ! nodeConst14 ) && ( ( ( ! ( nodeConst13 >= 1.0 ) ) && ( fn147( nodeConst18, nodeVar4, nodeVar11 ) <= max( ( ( ( nodeConst20.xyz / vec3<f32>( nodeConst20.w ) ).x - nodeConst18.x ) * 3.0 ), object.nodeUniform8 ) ) ) && ( dot( nodeVar9, fn23( nodeVar22 ) ) < 0.0 ) ) ) ) {

			nodeVar16 = true;
			nodeVar17 = nodeConst12;
			nodeVar18 = nodeConst13;
			break;
			

		}


	}

	let nodeConst21 = nodeVar18;

	if ( nodeVar16 ) {

		let nodeConst22 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVar17.x, ( 1.0 - nodeVar17.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst21 ), 1.0 ) );
		nodeVar23 = ( nodeConst22.xyz / vec3<f32>( nodeConst22.w ) );
		nodeVar24 = fn148( nodeVar23, nodeVar4, nodeVar7 );
		nodeVar25 = ( nodeVar24 <= object.nodeUniform3 );

		if ( nodeVar25 ) {

			nodeVar26 = textureSample( nodeUniform9, nodeUniform9_sampler, nodeVar17 );
			let nodeConst23 = nodeVar26;
			nodeVar27 = ( 1.0 - ( nodeVar24 / object.nodeUniform3 ) );
			let nodeConst24 = ( nodeVar27 * nodeVar27 );
			nodeVar15 = vec4<f32>( ( ( nodeConst23.xyz * vec3<f32>( nodeConst23.w ) ) * vec3<f32>( nodeConst24 ) ), ( nodeConst23.w * min( nodeConst24, 1.0 ) ) );
			

		}

		

	}

	nodeVar28 = max( dot( nodeVar15.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 0.0001 );
	nodeVar29 = ( nodeVar15.xyz * vec3<f32>( min( ( object.nodeUniform10 / nodeVar28 ), 1.0 ) ) );
	nodeVar15.x = nodeVar29[ 0 ];
	nodeVar15.y = nodeVar29[ 1 ];
	nodeVar15.z = nodeVar29[ 2 ];
	nodeVar30 = ( nodeVar15.xyz * vec3<f32>( object.nodeUniform11 ) );
	nodeVar15.x = nodeVar30[ 0 ];
	nodeVar15.y = nodeVar30[ 1 ];
	nodeVar15.z = nodeVar30[ 2 ];
	nodeVar15.w = ( nodeVar15.w * object.nodeUniform11 );

	// result

	output.color = max( nodeVar15, vec4<f32>( 0.0 ) );

	return output;

}
