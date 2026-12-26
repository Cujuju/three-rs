// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct StructType0 {
	color : vec4<f32>,
	hitDistance : f32
};

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : f32,
	
};
var<private> output : OutputType;

// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform2 : texture_depth_2d;
@binding( 2 ) @group( 0 ) var nodeUniform5 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform7_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform7 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform13_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform13 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec2<f32>,
	nodeUniform1 : f32,
	nodeUniform3 : mat4x4<f32>,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform6 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : mat4x4<f32>,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec2<u32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec2<u32>;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : vec3<f32>;
var<private> nodeVar18 : vec3<f32>;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : vec3<f32>;
var<private> nodeVar21 : vec3<f32>;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : vec3<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : vec2<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : bool;
var<private> nodeVar33 : vec2<f32>;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : bool;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : bool;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : vec2<f32>;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : vec2<f32>;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : vec2<f32>;
var<private> nodeVar46 : vec3<f32>;
var<private> nodeVar47 : bool;
var<private> nodeVar48 : vec4<f32>;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : vec3<f32>;
var<private> nodeVar51 : vec3<f32>;
var<private> nodeVar52 : StructType0;

// codes
fn tsl_mod_vec2( x : vec2f, y : vec2f ) -> vec2f { return x - y * floor( x / y ); }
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


fn fn10 ( normal : vec3<f32> ) -> mat3x3<f32> {

	var nodeVar0 : f32;


	if ( ( normal.z >= 0.0 ) ) {

		nodeVar0 = 1.0;

	} else {

		nodeVar0 = -1.0;

	}

	let nodeConst0 = nodeVar0;
	let nodeConst1 = ( -1.0 / ( nodeConst0 + normal.z ) );
	let nodeConst2 = ( ( normal.x * normal.y ) * nodeConst1 );
	let nodeConst3 = vec3<f32>( ( ( ( ( normal.x * normal.x ) * nodeConst1 ) * nodeConst0 ) + 1.0 ), ( nodeConst2 * nodeConst0 ), ( - ( normal.x * nodeConst0 ) ) );
	let nodeConst4 = vec3<f32>( nodeConst2, ( ( ( normal.y * normal.y ) * nodeConst1 ) + nodeConst0 ), ( - normal.y ) );

	return mat3x3<f32>( nodeConst3, nodeConst4, normal );

}


fn fn142 ( V : vec3<f32>, ax : f32, ay : f32, r1 : f32, r2 : f32 ) -> vec3<f32> {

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
	var nodeVar10 : vec3<f32>;
	var nodeVar11 : vec3<f32>;
	var nodeVar12 : vec3<f32>;

	nodeVar0 = normalize( vec3<f32>( ( ax * V.x ), ( ay * V.y ), V.z ) );
	nodeVar1 = min( ax, ay );
	nodeVar2 = ( 1.0 + length( V.xy ) );
	nodeVar3 = ( nodeVar1 * nodeVar1 );
	nodeVar4 = ( nodeVar2 * nodeVar2 );
	nodeVar5 = ( ( ( 1.0 - nodeVar3 ) * nodeVar4 ) / ( nodeVar4 + ( ( nodeVar3 * V.z ) * V.z ) ) );
	nodeVar6 = ( nodeVar0.z * nodeVar5 );
	nodeVar7 = ( 6.283185307179586 * r1 );
	nodeVar8 = ( ( ( 1.0 - r2 ) * ( 1.0 + nodeVar6 ) ) - nodeVar6 );
	nodeVar9 = sqrt( max( 0.0, ( 1.0 - ( nodeVar8 * nodeVar8 ) ) ) );
	nodeVar10 = vec3<f32>( ( nodeVar9 * cos( nodeVar7 ) ), ( nodeVar9 * sin( nodeVar7 ) ), nodeVar8 );
	nodeVar11 = ( nodeVar10 + nodeVar0 );
	nodeVar12 = normalize( vec3<f32>( ( ax * nodeVar11.x ), ( ay * nodeVar11.y ), max( 0.0, nodeVar11.z ) ) );

	return nodeVar12;

}


fn fn143 ( NoV : f32, roughness : f32 ) -> f32 {

	

	let nodeConst0 = ( 0.298475 * log( ( 39.4115 - ( 39.0029 * roughness ) ) ) );

	return clamp( ( ( pow( ( 1.0 - NoV ), 10.8649 ) * ( 1.0 - nodeConst0 ) ) + nodeConst0 ), 0.0, 1.0 );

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


fn fn144 ( point : vec3<f32>, linePointA : vec3<f32>, linePointB : vec3<f32> ) -> f32 {

	


	return ( length( cross( ( point - linePointA ), ( point - linePointB ) ) ) / length( ( linePointB - linePointA ) ) );

}


fn fn146 ( uvCoord : vec2<f32>, borderWidth : f32 ) -> f32 {

	


	return pow( smoothstep( 0.0, 1.0, smoothstep( 0.0, max( borderWidth, 0.0001 ), min( min( uvCoord.x, ( 1.0 - uvCoord.x ) ), min( uvCoord.y, ( 1.0 - uvCoord.y ) ) ) ) ), 0.125 );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputType {

	// flow
	// code

	nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );
	let nodeConst0 = tsl_mod_vec2( ( floor( ( nodeVarying0 * object.nodeUniform0 ) ) + floor( ( ( vec2<f32>( ( ( vec2<u32>( 3242174889u, 2447445414u ) * vec2<u32>( u32( ( i32( object.nodeUniform1 ) + 47 ) ) ) ) >> vec2<u32>( 8u, 8u ) ) ) * vec2<f32>( 5.960464477539063e-8 ) ) * vec2<f32>( 32.0 ) ) ) ), vec2<f32>( 32.0 ) );
	let nodeConst1 = ( ( ( nodeConst0.x * 0.7548776662466927 ) + ( nodeConst0.y * 0.5698402909980532 ) ) + 47.0 );
	nodeVar0 = vec4<f32>( fract( ( ( nodeConst1 * 1.324717957244746 ) * 0.7548776662466927 ) ), fract( ( ( nodeConst1 * 2.649435914489492 ) * 0.5698402909980532 ) ), fract( ( ( nodeConst1 * 3.974153871734238 ) * 0.419875421 ) ), fract( ( ( nodeConst1 * 5.298871828978984 ) * 0.43015970900194667 ) ) );
	var nodeVar1 : vec4<f32> = nodeVar0;
	let nodeConst2 = vec2<f32>( textureDimensions( nodeUniform2, 0 ) );
	nodeVar2 = ( ( floor( ( nodeVarying0 * nodeConst2 ) ) + vec2<f32>( 0.5 ) ) / nodeConst2 );
	nodeVar4 = textureDimensions( nodeUniform2, u32( 0 ) );
	nodeVar3 = textureLoad( nodeUniform2, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVar2 ) * vec2<f32>( nodeVar4 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar4 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	nodeVar5 = nodeVar3;

	if ( ( nodeVar5 >= 1.0 ) ) {

		discard;
		

	}

	let nodeConst3 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVar2.x, ( 1.0 - nodeVar2.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar5 ), 1.0 ) );
	nodeVar6 = ( nodeConst3.xyz / vec3<f32>( nodeConst3.w ) );
	nodeVar7 = ( object.nodeUniform4 * vec4<f32>( nodeVar6, 1.0 ) ).xyz;
	nodeVar9 = textureDimensions( nodeUniform5, u32( 0 ) );
	nodeVar8 = textureLoad( nodeUniform5, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar9 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar9 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).xy;
	nodeVar10 = fn23( nodeVar8 );
	nodeVar11 = normalize( nodeVar6 );
	nodeVar12 = normalize( ( - nodeVar11 ) );
	nodeVar13 = nodeVar1;
	nodeVar13.y = mix( nodeVar13.y, 0.0, ( object.nodeUniform6 * sqrt( nodeVar13.w ) ) );
	nodeVar14 = textureSample( nodeUniform7, nodeUniform7_sampler, nodeVarying0 );
	let nodeConst4 = nodeVar14.y;
	nodeVar15 = max( ( nodeConst4 * nodeConst4 ), 0.001 );
	let nodeConst5 = fn10( nodeVar10 );
	nodeVar16 = vec3<f32>( dot( nodeConst5[ 0u ], nodeVar12 ), dot( nodeConst5[ 1u ], nodeVar12 ), dot( nodeVar10, nodeVar12 ) );
	nodeVar17 = fn142( nodeVar16, nodeVar15, nodeVar15, nodeVar13.x, nodeVar13.y );

	if ( ( nodeVar17.z < 0.0 ) ) {

		nodeVar17 = ( - nodeVar17 );
		

	}

	nodeVar18 = normalize( reflect( ( - nodeVar12 ), normalize( ( ( ( nodeConst5[ 0u ] * vec3<f32>( nodeVar17.x ) ) + ( nodeConst5[ 1u ] * vec3<f32>( nodeVar17.y ) ) ) + ( nodeVar10 * vec3<f32>( nodeVar17.z ) ) ) ) ) );

	if ( ( dot( nodeVar18, nodeVar10 ) < 0.0 ) ) {

		nodeVar19 = max( ( nodeConst4 * nodeConst4 ), 0.001 );
		let nodeConst6 = fn10( nodeVar10 );
		nodeVar20 = vec3<f32>( dot( nodeConst6[ 0u ], nodeVar12 ), dot( nodeConst6[ 1u ], nodeVar12 ), dot( nodeVar10, nodeVar12 ) );
		let nodeConst7 = fract( ( nodeVar13 + ( nodeVar13 * vec4<f32>( 7.0 ) ) ) );
		nodeVar21 = fn142( nodeVar20, nodeVar19, nodeVar19, nodeConst7.x, nodeConst7.y );

		if ( ( nodeVar21.z < 0.0 ) ) {

			nodeVar21 = ( - nodeVar21 );
			

		}

		nodeVar18 = normalize( reflect( ( - nodeVar12 ), normalize( ( ( ( nodeConst6[ 0u ] * vec3<f32>( nodeVar21.x ) ) + ( nodeConst6[ 1u ] * vec3<f32>( nodeVar21.y ) ) ) + ( nodeVar10 * vec3<f32>( nodeVar21.z ) ) ) ) ) );
		

	}

	nodeVar22 = fn143( max( dot( nodeVar10, nodeVar12 ), 0.0 ), nodeConst4 );
	nodeVar23 = ( object.nodeUniform8 / max( dot( ( - nodeVar11 ), nodeVar10 ), 0.0001 ) );
	nodeVar24 = ( nodeVar6 + ( nodeVar18 * vec3<f32>( nodeVar23 ) ) );

	if ( ( nodeVar24.z > ( - object.nodeUniform9 ) ) ) {

		nodeVar24 = ( nodeVar6 + ( nodeVar18 * vec3<f32>( ( ( ( - object.nodeUniform9 ) - nodeVar6.z ) / nodeVar18.z ) ) ) );
		

	}

	let nodeConst8 = vec3<f32>( nodeVar2, nodeVar5 );
	let nodeConst9 = fn32( nodeVar24, object.nodeUniform10 );
	let nodeConst10 = ( nodeConst9.xy - nodeVar2 );

	if ( ( nodeConst10.x >= 0.0 ) ) {

		nodeVar25 = ( 1.0 - nodeVar2.x );

	} else {

		nodeVar25 = nodeVar2.x;

	}


	if ( ( nodeConst10.y >= 0.0 ) ) {

		nodeVar26 = ( 1.0 - nodeVar2.y );

	} else {

		nodeVar26 = nodeVar2.y;

	}

	let nodeConst11 = ( vec2<f32>( nodeVar25, nodeVar26 ) / max( abs( nodeConst10 ), vec2<f32>( 1e-9 ) ) );
	let nodeConst12 = mix( nodeConst8, nodeConst9, min( min( nodeConst11.x, nodeConst11.y ), 1.0 ) );
	let nodeConst13 = abs( ( ( nodeConst12.xy - nodeVar2 ) * object.nodeUniform0 ) );
	nodeVar27 = max( max( nodeConst13.x, nodeConst13.y ), 1.0 );
	let nodeConst14 = i32( max( ( clamp( object.nodeUniform11, 0.0, 1.0 ) * 64.0 ), 1.0 ) );
	nodeVar28 = vec2<f32>( ( 1.0 / object.nodeUniform0.x ), 0.0 );
	nodeVar29 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar30 = 0.0;
	nodeVar31 = 0.0;
	let nodeConst15 = ( nodeConst12 - nodeConst8 );
	nodeVar32 = false;
	nodeVar33 = vec2<f32>( 0.0, 0.0 );
	nodeVar34 = 0.0;
	nodeVar35 = 0.0;
	nodeVar36 = 0.0;
	nodeVar37 = false;
	nodeVar38 = 0.0;
	nodeVar39 = true;

	for ( var i : i32 = 0; i < ( nodeConst14 - 1 ); i ++ ) {

		let nodeConst16 = ( f32( i ) + 1.0 );
		let nodeConst17 = max( pow( ( ( nodeConst16 + ( nodeVar1.z - 0.5 ) ) / f32( nodeConst14 ) ), 2.0 ), ( nodeConst16 / nodeVar27 ) );
		let nodeConst18 = ( nodeConst8.xy + ( nodeConst15.xy * vec2<f32>( nodeConst17 ) ) );

		if ( ( ( ( nodeConst17 > 1.0 ) || any( ( nodeConst18 < vec2<f32>( 0.0, 0.0 ) ) ) ) || any( ( nodeConst18 > vec2<f32>( 1.0, 1.0 ) ) ) ) ) {

			break;
			

		}

		nodeVar40 = textureLoad( nodeUniform2, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst18 ) * vec2<f32>( nodeVar4 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar4 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		let nodeConst19 = nodeVar40;
		let nodeConst20 = fn29( ( nodeConst8.z + ( nodeConst15.z * nodeConst17 ) ), nodeConst19 );
		let nodeConst21 = nodeVar38;
		let nodeConst22 = nodeVar39;
		nodeVar38 = nodeConst17;
		nodeVar39 = nodeConst20;
		let nodeConst23 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst18.x, ( 1.0 - nodeConst18.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst19 ), 1.0 ) );
		let nodeConst24 = ( nodeConst23.xyz / vec3<f32>( nodeConst23.w ) );
		let nodeConst25 = ( nodeConst18 + nodeVar28 );
		let nodeConst26 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst25.x, ( 1.0 - nodeConst25.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst19 ), 1.0 ) );
		let nodeConst27 = mix( nodeConst8.xy, nodeConst12.xy, nodeConst21 );
		let nodeConst28 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst27.x, ( 1.0 - nodeConst27.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), mix( nodeConst8.z, nodeConst12.z, nodeConst21 ) ), 1.0 ) );
		let nodeConst29 = mix( nodeConst8.xy, nodeConst12.xy, nodeConst17 );
		let nodeConst30 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst29.x, ( 1.0 - nodeConst29.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), mix( nodeConst8.z, nodeConst12.z, nodeConst17 ) ), 1.0 ) );
		nodeVar41 = textureLoad( nodeUniform5, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst18 ) * vec2<f32>( nodeVar9 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar9 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).xy;

		if ( ( ( ! nodeConst20 ) && ( ( ( ! ( nodeConst19 >= 1.0 ) ) && ( fn144( nodeConst24, nodeVar6, nodeVar24 ) <= max( max( ( ( ( nodeConst26.xyz / vec3<f32>( nodeConst26.w ) ).x - nodeConst24.x ) * 3.0 ), object.nodeUniform12 ), distance( ( nodeConst28.xyz / vec3<f32>( nodeConst28.w ) ), ( nodeConst30.xyz / vec3<f32>( nodeConst30.w ) ) ) ) ) ) && ( dot( nodeVar18, fn23( nodeVar41 ) ) < 0.0 ) ) ) ) {

			nodeVar32 = true;
			nodeVar33 = nodeConst18;
			nodeVar34 = nodeConst19;
			nodeVar35 = nodeConst17;
			nodeVar36 = nodeConst21;
			nodeVar37 = nodeConst22;
			break;
			

		}


	}


	if ( ( nodeVar32 && nodeVar37 ) ) {


		for ( var i : i32 = 0; i < 8; i ++ ) {

			let nodeConst31 = ( ( nodeVar36 + nodeVar35 ) * 0.5 );
			let nodeConst32 = ( nodeConst8.xy + ( nodeConst15.xy * vec2<f32>( nodeConst31 ) ) );
			nodeVar42 = textureLoad( nodeUniform2, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst32 ) * vec2<f32>( nodeVar4 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar4 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst33 = nodeVar42;
			nodeVar43 = textureLoad( nodeUniform5, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst32 ) * vec2<f32>( nodeVar9 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar9 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).xy;

			if ( ( ( ! fn29( ( nodeConst8.z + ( nodeConst15.z * nodeConst31 ) ), nodeConst33 ) ) && ( dot( nodeVar18, fn23( nodeVar43 ) ) < 0.0 ) ) ) {

				nodeVar35 = nodeConst31;
				

			} else {

				nodeVar36 = nodeConst31;
				

			}


		}

		nodeVar33 = ( nodeConst8.xy + ( nodeConst15.xy * vec2<f32>( nodeVar35 ) ) );
		nodeVar44 = textureLoad( nodeUniform2, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVar33 ) * vec2<f32>( nodeVar4 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar4 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		nodeVar34 = nodeVar44;
		

	}


	if ( nodeVar32 ) {

		let nodeConst34 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVar33.x, ( 1.0 - nodeVar33.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar34 ), 1.0 ) );
		let nodeConst35 = ( nodeConst34.xyz / vec3<f32>( nodeConst34.w ) );
		let nodeConst36 = ( nodeVar33 + nodeVar28 );
		let nodeConst37 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst36.x, ( 1.0 - nodeConst36.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar34 ), 1.0 ) );
		nodeVar45 = textureLoad( nodeUniform5, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVar33 ) * vec2<f32>( nodeVar9 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar9 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).xy;
		nodeVar32 = ( ( ( ! ( nodeVar34 >= 1.0 ) ) && ( fn144( nodeConst35, nodeVar6, nodeVar24 ) <= max( ( ( ( nodeConst37.xyz / vec3<f32>( nodeConst37.w ) ).x - nodeConst35.x ) * 3.0 ), object.nodeUniform12 ) ) ) && ( dot( nodeVar18, fn23( nodeVar45 ) ) < 0.0 ) );
		

	}

	let nodeConst38 = nodeVar34;

	if ( nodeVar32 ) {

		let nodeConst39 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVar33.x, ( 1.0 - nodeVar33.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst38 ), 1.0 ) );
		nodeVar46 = ( nodeConst39.xyz / vec3<f32>( nodeConst39.w ) );
		nodeVar47 = ( 0.0 <= object.nodeUniform8 );

		if ( nodeVar47 ) {

			nodeVar48 = textureSample( nodeUniform13, nodeUniform13_sampler, nodeVar33 );
			let nodeConst40 = nodeVar48;
			let nodeConst41 = fn146( nodeVar33, ( object.nodeUniform14 * ( 1.0 - min( ( nodeConst4 / 0.25 ), 1.0 ) ) ) );
			nodeVar31 = 1.0;
			nodeVar29 = vec4<f32>( ( ( nodeConst40.xyz * vec3<f32>( nodeConst40.w ) ) * vec3<f32>( nodeConst41 ) ), ( nodeConst40.w * nodeConst41 ) );
			nodeVar30 = ( distance( nodeVar7, ( object.nodeUniform4 * vec4<f32>( nodeVar46, 1.0 ) ).xyz ) * nodeVar22 );
			

		}

		

	}


	if ( ( nodeVar31 == 0.0 ) ) {

		nodeVar30 = 10000.0;
		

	}

	nodeVar49 = max( dot( nodeVar29.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 0.0001 );
	nodeVar50 = ( nodeVar29.xyz * vec3<f32>( min( ( object.nodeUniform15 / nodeVar49 ), 1.0 ) ) );
	nodeVar29.x = nodeVar50[ 0 ];
	nodeVar29.y = nodeVar50[ 1 ];
	nodeVar29.z = nodeVar50[ 2 ];
	nodeVar51 = ( nodeVar29.xyz * vec3<f32>( object.nodeUniform16 ) );
	nodeVar29.x = nodeVar51[ 0 ];
	nodeVar29.y = nodeVar51[ 1 ];
	nodeVar29.z = nodeVar51[ 2 ];
	nodeVar29.w = ( nodeVar29.w * object.nodeUniform16 );
	nodeVar52 = StructType0( max( nodeVar29, vec4<f32>( 0.0 ) ), nodeVar30 );
	output.m0 = nodeVar52.color;
	output.m1 = nodeVar52.hitDistance;

	// result

	return output;

}
