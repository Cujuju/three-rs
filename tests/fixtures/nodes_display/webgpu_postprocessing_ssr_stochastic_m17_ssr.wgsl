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
@binding( 3 ) @group( 0 ) var nodeUniform7 : texture_2d<f32>;
@binding( 4 ) @group( 0 ) var nodeUniform13_sampler : sampler;
@binding( 5 ) @group( 0 ) var nodeUniform13 : texture_2d<f32>;
@binding( 6 ) @group( 0 ) var nodeUniform18 : texture_depth_2d;
@binding( 7 ) @group( 0 ) var nodeUniform20_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform20 : texture_2d<f32>;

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
	nodeUniform14 : vec2<f32>,
	nodeUniform15 : vec2<f32>,
	nodeUniform16 : u32,
	nodeUniform17 : mat4x4<f32>,
	nodeUniform19 : vec2<f32>,
	nodeUniform21 : f32,
	nodeUniform22 : f32,
	nodeUniform23 : f32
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
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : vec2<u32>;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : vec3<f32>;
var<private> nodeVar18 : vec3<f32>;
var<private> nodeVar20 : vec3<f32>;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : vec3<f32>;
var<private> nodeVar23 : vec3<f32>;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec3<f32>;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : vec2<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : bool;
var<private> nodeVar35 : vec2<f32>;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : bool;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : vec2<f32>;
var<private> nodeVar41 : vec3<f32>;
var<private> nodeVar42 : bool;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : vec4<f32>;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : vec4<f32>;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : f32;
var<private> nodeVar52 : vec4<f32>;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : vec4<f32>;
var<private> nodeVar55 : bool;
var<private> nodeVar56 : vec3<f32>;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : f32;
var<private> nodeVar59 : vec2<u32>;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : f32;
var<private> nodeVar62 : vec4<f32>;
var<private> nodeVar63 : f32;
var<private> nodeVar64 : vec4<f32>;
var<private> nodeVar65 : f32;
var<private> nodeVar66 : vec4<f32>;
var<private> nodeVar67 : vec4<f32>;
var<private> nodeVar68 : f32;
var<private> nodeVar69 : vec3<f32>;
var<private> nodeVar70 : vec3<f32>;
var<private> nodeVar71 : StructType0;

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


fn fn163 ( point : vec3<f32>, linePointA : vec3<f32>, linePointB : vec3<f32> ) -> f32 {

	


	return ( length( cross( ( point - linePointA ), ( point - linePointB ) ) ) / length( ( linePointB - linePointA ) ) );

}


fn fn165 ( uvCoord : vec2<f32>, borderWidth : f32 ) -> f32 {

	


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
	nodeVar15 = textureDimensions( nodeUniform7, u32( 0 ) );
	nodeVar14 = textureLoad( nodeUniform7, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar15 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar15 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).xy;
	let nodeConst4 = nodeVar14.y;
	nodeVar16 = max( ( nodeConst4 * nodeConst4 ), 0.001 );
	let nodeConst5 = fn10( nodeVar10 );
	nodeVar17 = vec3<f32>( dot( nodeConst5[ 0u ], nodeVar12 ), dot( nodeConst5[ 1u ], nodeVar12 ), dot( nodeVar10, nodeVar12 ) );
	nodeVar18 = fn142( nodeVar17, nodeVar16, nodeVar16, nodeVar13.x, nodeVar13.y );

	if ( ( nodeVar18.z < 0.0 ) ) {

		nodeVar18 = ( - nodeVar18 );
		

	}

	var nodeVar19 : vec3<f32> = normalize( reflect( ( - nodeVar12 ), normalize( ( ( ( nodeConst5[ 0u ] * vec3<f32>( nodeVar18.x ) ) + ( nodeConst5[ 1u ] * vec3<f32>( nodeVar18.y ) ) ) + ( nodeVar10 * vec3<f32>( nodeVar18.z ) ) ) ) ) );
	nodeVar20 = nodeVar19;

	if ( ( dot( nodeVar20, nodeVar10 ) < 0.0 ) ) {

		nodeVar21 = max( ( nodeConst4 * nodeConst4 ), 0.001 );
		let nodeConst6 = fn10( nodeVar10 );
		nodeVar22 = vec3<f32>( dot( nodeConst6[ 0u ], nodeVar12 ), dot( nodeConst6[ 1u ], nodeVar12 ), dot( nodeVar10, nodeVar12 ) );
		let nodeConst7 = fract( ( nodeVar13 + ( nodeVar13 * vec4<f32>( 7.0 ) ) ) );
		nodeVar23 = fn142( nodeVar22, nodeVar21, nodeVar21, nodeConst7.x, nodeConst7.y );

		if ( ( nodeVar23.z < 0.0 ) ) {

			nodeVar23 = ( - nodeVar23 );
			

		}

		nodeVar20 = normalize( reflect( ( - nodeVar12 ), normalize( ( ( ( nodeConst6[ 0u ] * vec3<f32>( nodeVar23.x ) ) + ( nodeConst6[ 1u ] * vec3<f32>( nodeVar23.y ) ) ) + ( nodeVar10 * vec3<f32>( nodeVar23.z ) ) ) ) ) );
		

	}

	nodeVar24 = fn143( max( dot( nodeVar10, nodeVar12 ), 0.0 ), nodeConst4 );
	nodeVar25 = ( object.nodeUniform8 / max( dot( ( - nodeVar11 ), nodeVar10 ), 0.0001 ) );
	nodeVar26 = ( nodeVar6 + ( nodeVar20 * vec3<f32>( nodeVar25 ) ) );

	if ( ( nodeVar26.z > ( - object.nodeUniform9 ) ) ) {

		nodeVar26 = ( nodeVar6 + ( nodeVar20 * vec3<f32>( ( ( ( - object.nodeUniform9 ) - nodeVar6.z ) / nodeVar20.z ) ) ) );
		

	}

	let nodeConst8 = vec3<f32>( nodeVar2, nodeVar5 );
	let nodeConst9 = fn32( nodeVar26, object.nodeUniform10 );
	let nodeConst10 = ( nodeConst9.xy - nodeVar2 );

	if ( ( nodeConst10.x >= 0.0 ) ) {

		nodeVar27 = ( 1.0 - nodeVar2.x );

	} else {

		nodeVar27 = nodeVar2.x;

	}


	if ( ( nodeConst10.y >= 0.0 ) ) {

		nodeVar28 = ( 1.0 - nodeVar2.y );

	} else {

		nodeVar28 = nodeVar2.y;

	}

	let nodeConst11 = ( vec2<f32>( nodeVar27, nodeVar28 ) / max( abs( nodeConst10 ), vec2<f32>( 1e-9 ) ) );
	let nodeConst12 = mix( nodeConst8, nodeConst9, min( min( nodeConst11.x, nodeConst11.y ), 1.0 ) );
	let nodeConst13 = abs( ( ( nodeConst12.xy - nodeVar2 ) * object.nodeUniform0 ) );
	nodeVar29 = max( max( nodeConst13.x, nodeConst13.y ), 1.0 );
	let nodeConst14 = i32( max( ( clamp( object.nodeUniform11, 0.0, 1.0 ) * 64.0 ), 1.0 ) );
	nodeVar30 = vec2<f32>( ( 1.0 / object.nodeUniform0.x ), 0.0 );
	nodeVar31 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar32 = 0.0;
	nodeVar33 = 0.0;
	let nodeConst15 = ( nodeConst12 - nodeConst8 );
	nodeVar34 = false;
	nodeVar35 = vec2<f32>( 0.0, 0.0 );
	nodeVar36 = 0.0;
	nodeVar37 = 0.0;
	nodeVar38 = true;

	for ( var i : i32 = 0; i < ( nodeConst14 - 1 ); i ++ ) {

		let nodeConst16 = ( f32( i ) + 1.0 );
		let nodeConst17 = max( pow( ( ( nodeConst16 + ( nodeVar1.z - 0.5 ) ) / f32( nodeConst14 ) ), 3.0 ), ( nodeConst16 / nodeVar29 ) );
		let nodeConst18 = ( nodeConst8.xy + ( nodeConst15.xy * vec2<f32>( nodeConst17 ) ) );

		if ( ( ( ( nodeConst17 > 1.0 ) || any( ( nodeConst18 < vec2<f32>( 0.0, 0.0 ) ) ) ) || any( ( nodeConst18 > vec2<f32>( 1.0, 1.0 ) ) ) ) ) {

			break;
			

		}

		nodeVar39 = textureLoad( nodeUniform2, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst18 ) * vec2<f32>( nodeVar4 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar4 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		let nodeConst19 = nodeVar39;
		let nodeConst20 = fn29( ( nodeConst8.z + ( nodeConst15.z * nodeConst17 ) ), nodeConst19 );
		let nodeConst21 = nodeVar37;
		let nodeConst22 = nodeVar38;
		nodeVar37 = nodeConst17;
		nodeVar38 = nodeConst20;
		let nodeConst23 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst18.x, ( 1.0 - nodeConst18.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst19 ), 1.0 ) );
		let nodeConst24 = ( nodeConst23.xyz / vec3<f32>( nodeConst23.w ) );
		let nodeConst25 = ( nodeConst18 + nodeVar30 );
		let nodeConst26 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst25.x, ( 1.0 - nodeConst25.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst19 ), 1.0 ) );
		nodeVar40 = textureLoad( nodeUniform5, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst18 ) * vec2<f32>( nodeVar9 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar9 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).xy;

		if ( ( ( ! nodeConst20 ) && ( ( ( ! ( nodeConst19 >= 1.0 ) ) && ( fn163( nodeConst24, nodeVar6, nodeVar26 ) <= max( ( ( ( nodeConst26.xyz / vec3<f32>( nodeConst26.w ) ).x - nodeConst24.x ) * 3.0 ), object.nodeUniform12 ) ) ) && ( dot( nodeVar20, fn23( nodeVar40 ) ) < 0.0 ) ) ) ) {

			nodeVar34 = true;
			nodeVar35 = nodeConst18;
			nodeVar36 = nodeConst19;
			break;
			

		}


	}

	let nodeConst27 = nodeVar36;

	if ( nodeVar34 ) {

		let nodeConst28 = ( object.nodeUniform3 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVar35.x, ( 1.0 - nodeVar35.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst27 ), 1.0 ) );
		nodeVar41 = ( nodeConst28.xyz / vec3<f32>( nodeConst28.w ) );
		nodeVar42 = ( 0.0 <= object.nodeUniform8 );

		if ( nodeVar42 ) {

			let nodeConst29 = vec2<f32>( textureDimensions( nodeUniform13, 0 ) );
			let nodeConst30 = vec2<i32>( ( nodeVar35 * nodeConst29 ) );
			nodeVar43 = textureLoad( nodeUniform13, nodeConst30, u32( 0u ) );
			let nodeConst31 = nodeVar43;
			nodeVar44 = textureLoad( nodeUniform2, nodeConst30, u32( 0u ) );
			let nodeConst32 = nodeVar44;
			let nodeConst33 = ( ( ( object.nodeUniform14.x * object.nodeUniform14.y ) / ( ( ( object.nodeUniform14.y - object.nodeUniform14.x ) * nodeConst32 ) - object.nodeUniform14.y ) ) - nodeConst31.z );
			let nodeConst34 = ( ( nodeVar35 - ( nodeConst31.xy * vec2<f32>( 0.5, -0.5 ) ) ) + object.nodeUniform15 );
			let nodeConst35 = ( nodeConst30 + vec2<i32>( 1, 0 ) );
			nodeVar46 = textureLoad( nodeUniform2, nodeConst35, u32( 0u ) );
			nodeVar47 = textureLoad( nodeUniform13, nodeConst35, u32( 0u ) );
			let nodeConst36 = ( ( ( ( object.nodeUniform14.x * object.nodeUniform14.y ) / ( ( ( object.nodeUniform14.y - object.nodeUniform14.x ) * nodeVar46 ) - object.nodeUniform14.y ) ) - nodeVar47.z ) - nodeConst33 );
			let nodeConst37 = ( nodeConst30 + vec2<i32>( -1, 0 ) );
			nodeVar48 = textureLoad( nodeUniform2, nodeConst37, u32( 0u ) );
			nodeVar49 = textureLoad( nodeUniform13, nodeConst37, u32( 0u ) );
			let nodeConst38 = ( nodeConst33 - ( ( ( object.nodeUniform14.x * object.nodeUniform14.y ) / ( ( ( object.nodeUniform14.y - object.nodeUniform14.x ) * nodeVar48 ) - object.nodeUniform14.y ) ) - nodeVar49.z ) );

			if ( ( abs( nodeConst36 ) < abs( nodeConst38 ) ) ) {

				nodeVar45 = nodeConst36;

			} else {

				nodeVar45 = nodeConst38;

			}

			let nodeConst39 = ( nodeConst30 + vec2<i32>( 0, 1 ) );
			nodeVar51 = textureLoad( nodeUniform2, nodeConst39, u32( 0u ) );
			nodeVar52 = textureLoad( nodeUniform13, nodeConst39, u32( 0u ) );
			let nodeConst40 = ( ( ( ( object.nodeUniform14.x * object.nodeUniform14.y ) / ( ( ( object.nodeUniform14.y - object.nodeUniform14.x ) * nodeVar51 ) - object.nodeUniform14.y ) ) - nodeVar52.z ) - nodeConst33 );
			let nodeConst41 = ( nodeConst30 + vec2<i32>( 0, -1 ) );
			nodeVar53 = textureLoad( nodeUniform2, nodeConst41, u32( 0u ) );
			nodeVar54 = textureLoad( nodeUniform13, nodeConst41, u32( 0u ) );
			let nodeConst42 = ( nodeConst33 - ( ( ( object.nodeUniform14.x * object.nodeUniform14.y ) / ( ( ( object.nodeUniform14.y - object.nodeUniform14.x ) * nodeVar53 ) - object.nodeUniform14.y ) ) - nodeVar54.z ) );

			if ( ( abs( nodeConst40 ) < abs( nodeConst42 ) ) ) {

				nodeVar50 = nodeConst40;

			} else {

				nodeVar50 = nodeConst42;

			}

			let nodeConst43 = vec2<f32>( nodeVar45, nodeVar50 );
			let nodeConst44 = ( ( nodeConst34 * nodeConst29 ) - vec2<f32>( 0.5 ) );
			nodeVar55 = bool( object.nodeUniform16 );
			let nodeConst45 = ( ( ( nodeVar55 && ( ! ( nodeConst32 >= 1.0 ) ) ) && all( ( nodeConst34 >= vec2<f32>( 0.0 ) ) ) ) && all( ( nodeConst34 <= vec2<f32>( 1.0 ) ) ) );
			let nodeConst46 = max( ( ( ( abs( object.nodeUniform17[ 1u ].y ) * abs( nodeConst33 ) ) * 3.0 ) / nodeConst29.y ), 0.001 );
			nodeVar56 = vec3<f32>( 0.0, 0.0, 0.0 );
			nodeVar57 = 0.0;
			let nodeConst47 = floor( nodeConst44 );
			let nodeConst48 = ( ( ( nodeConst47 + vec2<f32>( 0.0, 0.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst29 );
			nodeVar59 = textureDimensions( nodeUniform18, u32( 0 ) );
			nodeVar58 = textureLoad( nodeUniform18, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst48 ) * vec2<f32>( nodeVar59 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar59 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst49 = nodeVar58;
			let nodeConst50 = fract( nodeConst44 );
			let nodeConst51 = ( ( ( 1.0 - nodeConst50.x ) * ( 1.0 - nodeConst50.y ) ) * f32( ( ( ! ( nodeConst49 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform19.x * object.nodeUniform19.y ) / ( ( ( object.nodeUniform19.y - object.nodeUniform19.x ) * nodeConst49 ) - object.nodeUniform19.y ) ) - ( nodeConst33 + dot( nodeConst43, ( vec2<f32>( 0.0, 0.0 ) - nodeConst50 ) ) ) ) ) <= nodeConst46 ) ) ) );
			nodeVar60 = textureSample( nodeUniform20, nodeUniform20_sampler, nodeConst48 );
			nodeVar56 = ( nodeVar56 + ( nodeVar60.xyz * vec3<f32>( nodeConst51 ) ) );
			nodeVar57 = ( nodeVar57 + nodeConst51 );
			let nodeConst52 = ( ( ( nodeConst47 + vec2<f32>( 1.0, 0.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst29 );
			nodeVar61 = textureLoad( nodeUniform18, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst52 ) * vec2<f32>( nodeVar59 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar59 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst53 = nodeVar61;
			let nodeConst54 = ( ( nodeConst50.x * ( 1.0 - nodeConst50.y ) ) * f32( ( ( ! ( nodeConst53 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform19.x * object.nodeUniform19.y ) / ( ( ( object.nodeUniform19.y - object.nodeUniform19.x ) * nodeConst53 ) - object.nodeUniform19.y ) ) - ( nodeConst33 + dot( nodeConst43, ( vec2<f32>( 1.0, 0.0 ) - nodeConst50 ) ) ) ) ) <= nodeConst46 ) ) ) );
			nodeVar62 = textureSample( nodeUniform20, nodeUniform20_sampler, nodeConst52 );
			nodeVar56 = ( nodeVar56 + ( nodeVar62.xyz * vec3<f32>( nodeConst54 ) ) );
			nodeVar57 = ( nodeVar57 + nodeConst54 );
			let nodeConst55 = ( ( ( nodeConst47 + vec2<f32>( 0.0, 1.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst29 );
			nodeVar63 = textureLoad( nodeUniform18, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst55 ) * vec2<f32>( nodeVar59 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar59 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst56 = nodeVar63;
			let nodeConst57 = ( ( ( 1.0 - nodeConst50.x ) * nodeConst50.y ) * f32( ( ( ! ( nodeConst56 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform19.x * object.nodeUniform19.y ) / ( ( ( object.nodeUniform19.y - object.nodeUniform19.x ) * nodeConst56 ) - object.nodeUniform19.y ) ) - ( nodeConst33 + dot( nodeConst43, ( vec2<f32>( 0.0, 1.0 ) - nodeConst50 ) ) ) ) ) <= nodeConst46 ) ) ) );
			nodeVar64 = textureSample( nodeUniform20, nodeUniform20_sampler, nodeConst55 );
			nodeVar56 = ( nodeVar56 + ( nodeVar64.xyz * vec3<f32>( nodeConst57 ) ) );
			nodeVar57 = ( nodeVar57 + nodeConst57 );
			let nodeConst58 = ( ( ( nodeConst47 + vec2<f32>( 1.0, 1.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst29 );
			nodeVar65 = textureLoad( nodeUniform18, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst58 ) * vec2<f32>( nodeVar59 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar59 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst59 = nodeVar65;
			let nodeConst60 = ( ( nodeConst50.x * nodeConst50.y ) * f32( ( ( ! ( nodeConst59 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform19.x * object.nodeUniform19.y ) / ( ( ( object.nodeUniform19.y - object.nodeUniform19.x ) * nodeConst59 ) - object.nodeUniform19.y ) ) - ( nodeConst33 + dot( nodeConst43, ( vec2<f32>( 1.0, 1.0 ) - nodeConst50 ) ) ) ) ) <= nodeConst46 ) ) ) );
			nodeVar66 = textureSample( nodeUniform20, nodeUniform20_sampler, nodeConst58 );
			nodeVar56 = ( nodeVar56 + ( nodeVar66.xyz * vec3<f32>( nodeConst60 ) ) );
			nodeVar57 = ( nodeVar57 + nodeConst60 );

			if ( nodeConst45 ) {

				nodeVar67 = vec4<f32>( ( nodeVar56 / vec3<f32>( max( nodeVar57, 0.000001 ) ) ), nodeVar57 );

			} else {

				nodeVar67 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

			}

			let nodeConst61 = nodeVar67;
			let nodeConst62 = fn165( nodeVar35, ( object.nodeUniform21 * ( 1.0 - min( ( nodeConst4 / 0.25 ), 1.0 ) ) ) );
			nodeVar33 = 1.0;
			nodeVar31 = vec4<f32>( ( ( nodeConst61.xyz * vec3<f32>( nodeConst61.w ) ) * vec3<f32>( nodeConst62 ) ), ( nodeConst61.w * nodeConst62 ) );
			nodeVar32 = ( distance( nodeVar7, ( object.nodeUniform4 * vec4<f32>( nodeVar41, 1.0 ) ).xyz ) * nodeVar24 );
			

		}

		

	}


	if ( ( nodeVar33 == 0.0 ) ) {

		nodeVar32 = 10000.0;
		

	}

	nodeVar68 = max( dot( nodeVar31.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 0.0001 );
	nodeVar69 = ( nodeVar31.xyz * vec3<f32>( min( ( object.nodeUniform22 / nodeVar68 ), 1.0 ) ) );
	nodeVar31.x = nodeVar69[ 0 ];
	nodeVar31.y = nodeVar69[ 1 ];
	nodeVar31.z = nodeVar69[ 2 ];
	nodeVar70 = ( nodeVar31.xyz * vec3<f32>( object.nodeUniform23 ) );
	nodeVar31.x = nodeVar70[ 0 ];
	nodeVar31.y = nodeVar70[ 1 ];
	nodeVar31.z = nodeVar70[ 2 ];
	nodeVar31.w = ( nodeVar31.w * object.nodeUniform23 );
	nodeVar71 = StructType0( max( nodeVar31, vec4<f32>( 0.0 ) ), nodeVar32 );
	output.m0 = nodeVar71.color;
	output.m1 = nodeVar71.hitDistance;

	// result

	return output;

}
