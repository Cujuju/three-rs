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
@binding( 3 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform10 : texture_2d<f32>;
@binding( 6 ) @group( 0 ) var nodeUniform15 : texture_depth_2d;
@binding( 7 ) @group( 0 ) var nodeUniform17_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform17 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform4 : f32,
	nodeUniform5 : f32,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : vec2<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform11 : vec2<f32>,
	nodeUniform12 : vec2<f32>,
	nodeUniform13 : u32,
	nodeUniform14 : mat4x4<f32>,
	nodeUniform16 : vec2<f32>,
	nodeUniform18 : f32,
	nodeUniform19 : f32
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
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : vec2<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : bool;
var<private> nodeVar18 : vec2<f32>;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : bool;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec2<f32>;
var<private> nodeVar24 : vec3<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : bool;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : bool;
var<private> nodeVar40 : vec3<f32>;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : vec2<u32>;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : vec4<f32>;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : vec4<f32>;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : vec4<f32>;
var<private> nodeVar51 : vec4<f32>;
var<private> nodeVar52 : f32;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : vec3<f32>;
var<private> nodeVar55 : vec3<f32>;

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


fn fn144 ( point : vec3<f32>, linePointA : vec3<f32>, linePointB : vec3<f32> ) -> f32 {

	


	return ( length( cross( ( point - linePointA ), ( point - linePointB ) ) ) / length( ( linePointB - linePointA ) ) );

}


fn fn145 ( point : vec3<f32>, planePoint : vec3<f32>, planeNormal : vec3<f32> ) -> f32 {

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
	nodeVar9 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeVarying0 ).xy;

	if ( ( nodeVar9.x <= 0.0 ) ) {

		discard;
		

	}

	nodeVar10 = normalize( reflect( nodeVar8, nodeVar7 ) );
	nodeVar11 = ( object.nodeUniform4 / max( dot( ( - nodeVar8 ), nodeVar7 ), 0.0001 ) );
	nodeVar12 = ( nodeVar4 + ( nodeVar10 * vec3<f32>( nodeVar11 ) ) );

	if ( ( nodeVar12.z > ( - object.nodeUniform5 ) ) ) {

		nodeVar12 = ( nodeVar4 + ( nodeVar10 * vec3<f32>( ( ( ( - object.nodeUniform5 ) - nodeVar4.z ) / nodeVar10.z ) ) ) );
		

	}

	let nodeConst2 = vec3<f32>( nodeVar0, nodeVar3 );
	let nodeConst3 = fn32( nodeVar12, object.nodeUniform6 );
	let nodeConst4 = ( nodeConst3.xy - nodeVar0 );

	if ( ( nodeConst4.x >= 0.0 ) ) {

		nodeVar13 = ( 1.0 - nodeVar0.x );

	} else {

		nodeVar13 = nodeVar0.x;

	}


	if ( ( nodeConst4.y >= 0.0 ) ) {

		nodeVar14 = ( 1.0 - nodeVar0.y );

	} else {

		nodeVar14 = nodeVar0.y;

	}

	let nodeConst5 = ( vec2<f32>( nodeVar13, nodeVar14 ) / max( abs( nodeConst4 ), vec2<f32>( 1e-9 ) ) );
	let nodeConst6 = mix( nodeConst2, nodeConst3, min( min( nodeConst5.x, nodeConst5.y ), 1.0 ) );
	let nodeConst7 = abs( ( ( nodeConst6.xy - nodeVar0 ) * object.nodeUniform7 ) );
	let nodeConst8 = max( trunc( ( max( nodeConst7.x, nodeConst7.y ) * clamp( object.nodeUniform8, 0.0, 1.0 ) ) ), 1.0 );
	let nodeConst9 = i32( nodeConst8 );
	nodeVar15 = vec2<f32>( ( 1.0 / object.nodeUniform7.x ), 0.0 );
	nodeVar16 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	let nodeConst10 = ( nodeConst6 - nodeConst2 );
	nodeVar17 = false;
	nodeVar18 = vec2<f32>( 0.0, 0.0 );
	nodeVar19 = 0.0;
	nodeVar20 = 0.0;
	nodeVar21 = true;

	for ( var i : i32 = 0; i < ( nodeConst9 - 1 ); i ++ ) {

		let nodeConst11 = ( ( f32( i ) + 1.0 ) / f32( nodeConst9 ) );
		let nodeConst12 = ( nodeConst2.xy + ( nodeConst10.xy * vec2<f32>( nodeConst11 ) ) );

		if ( ( ( ( nodeConst11 > 1.0 ) || any( ( nodeConst12 < vec2<f32>( 0.0, 0.0 ) ) ) ) || any( ( nodeConst12 > vec2<f32>( 1.0, 1.0 ) ) ) ) ) {

			break;
			

		}

		nodeVar22 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst12 ) * vec2<f32>( nodeVar2 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar2 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		let nodeConst13 = nodeVar22;
		let nodeConst14 = fn29( ( nodeConst2.z + ( nodeConst10.z * nodeConst11 ) ), nodeConst13 );
		let nodeConst15 = nodeVar20;
		let nodeConst16 = nodeVar21;
		nodeVar20 = nodeConst11;
		nodeVar21 = nodeConst14;
		let nodeConst17 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst12.x, ( 1.0 - nodeConst12.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst13 ), 1.0 ) );
		let nodeConst18 = ( nodeConst17.xyz / vec3<f32>( nodeConst17.w ) );
		let nodeConst19 = ( nodeConst12 + nodeVar15 );
		let nodeConst20 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst19.x, ( 1.0 - nodeConst19.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst13 ), 1.0 ) );
		nodeVar23 = textureLoad( nodeUniform2, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst12 ) * vec2<f32>( nodeVar6 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar6 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) ).xy;

		if ( ( ( ! nodeConst14 ) && ( ( ( ! ( nodeConst13 >= 1.0 ) ) && ( fn144( nodeConst18, nodeVar4, nodeVar12 ) <= max( ( ( ( nodeConst20.xyz / vec3<f32>( nodeConst20.w ) ).x - nodeConst18.x ) * 3.0 ), object.nodeUniform9 ) ) ) && ( dot( nodeVar10, fn23( nodeVar23 ) ) < 0.0 ) ) ) ) {

			nodeVar17 = true;
			nodeVar18 = nodeConst12;
			nodeVar19 = nodeConst13;
			break;
			

		}


	}

	let nodeConst21 = nodeVar19;

	if ( nodeVar17 ) {

		let nodeConst22 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVar18.x, ( 1.0 - nodeVar18.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst21 ), 1.0 ) );
		nodeVar24 = ( nodeConst22.xyz / vec3<f32>( nodeConst22.w ) );
		nodeVar25 = fn145( nodeVar24, nodeVar4, nodeVar7 );
		nodeVar26 = ( nodeVar25 <= object.nodeUniform4 );

		if ( nodeVar26 ) {

			let nodeConst23 = vec2<f32>( textureDimensions( nodeUniform10, 0 ) );
			let nodeConst24 = vec2<i32>( ( nodeVar18 * nodeConst23 ) );
			nodeVar27 = textureLoad( nodeUniform10, nodeConst24, u32( 0u ) );
			let nodeConst25 = nodeVar27;
			nodeVar28 = textureLoad( nodeUniform0, nodeConst24, u32( 0u ) );
			let nodeConst26 = nodeVar28;
			let nodeConst27 = ( ( ( object.nodeUniform11.x * object.nodeUniform11.y ) / ( ( ( object.nodeUniform11.y - object.nodeUniform11.x ) * nodeConst26 ) - object.nodeUniform11.y ) ) - nodeConst25.z );
			let nodeConst28 = ( ( nodeVar18 - ( nodeConst25.xy * vec2<f32>( 0.5, -0.5 ) ) ) + object.nodeUniform12 );
			let nodeConst29 = ( nodeConst24 + vec2<i32>( 1, 0 ) );
			nodeVar30 = textureLoad( nodeUniform0, nodeConst29, u32( 0u ) );
			nodeVar31 = textureLoad( nodeUniform10, nodeConst29, u32( 0u ) );
			let nodeConst30 = ( ( ( ( object.nodeUniform11.x * object.nodeUniform11.y ) / ( ( ( object.nodeUniform11.y - object.nodeUniform11.x ) * nodeVar30 ) - object.nodeUniform11.y ) ) - nodeVar31.z ) - nodeConst27 );
			let nodeConst31 = ( nodeConst24 + vec2<i32>( -1, 0 ) );
			nodeVar32 = textureLoad( nodeUniform0, nodeConst31, u32( 0u ) );
			nodeVar33 = textureLoad( nodeUniform10, nodeConst31, u32( 0u ) );
			let nodeConst32 = ( nodeConst27 - ( ( ( object.nodeUniform11.x * object.nodeUniform11.y ) / ( ( ( object.nodeUniform11.y - object.nodeUniform11.x ) * nodeVar32 ) - object.nodeUniform11.y ) ) - nodeVar33.z ) );

			if ( ( abs( nodeConst30 ) < abs( nodeConst32 ) ) ) {

				nodeVar29 = nodeConst30;

			} else {

				nodeVar29 = nodeConst32;

			}

			let nodeConst33 = ( nodeConst24 + vec2<i32>( 0, 1 ) );
			nodeVar35 = textureLoad( nodeUniform0, nodeConst33, u32( 0u ) );
			nodeVar36 = textureLoad( nodeUniform10, nodeConst33, u32( 0u ) );
			let nodeConst34 = ( ( ( ( object.nodeUniform11.x * object.nodeUniform11.y ) / ( ( ( object.nodeUniform11.y - object.nodeUniform11.x ) * nodeVar35 ) - object.nodeUniform11.y ) ) - nodeVar36.z ) - nodeConst27 );
			let nodeConst35 = ( nodeConst24 + vec2<i32>( 0, -1 ) );
			nodeVar37 = textureLoad( nodeUniform0, nodeConst35, u32( 0u ) );
			nodeVar38 = textureLoad( nodeUniform10, nodeConst35, u32( 0u ) );
			let nodeConst36 = ( nodeConst27 - ( ( ( object.nodeUniform11.x * object.nodeUniform11.y ) / ( ( ( object.nodeUniform11.y - object.nodeUniform11.x ) * nodeVar37 ) - object.nodeUniform11.y ) ) - nodeVar38.z ) );

			if ( ( abs( nodeConst34 ) < abs( nodeConst36 ) ) ) {

				nodeVar34 = nodeConst34;

			} else {

				nodeVar34 = nodeConst36;

			}

			let nodeConst37 = vec2<f32>( nodeVar29, nodeVar34 );
			let nodeConst38 = ( ( nodeConst28 * nodeConst23 ) - vec2<f32>( 0.5 ) );
			nodeVar39 = bool( object.nodeUniform13 );
			let nodeConst39 = ( ( ( nodeVar39 && ( ! ( nodeConst26 >= 1.0 ) ) ) && all( ( nodeConst28 >= vec2<f32>( 0.0 ) ) ) ) && all( ( nodeConst28 <= vec2<f32>( 1.0 ) ) ) );
			let nodeConst40 = max( ( ( ( abs( object.nodeUniform14[ 1u ].y ) * abs( nodeConst27 ) ) * 3.0 ) / nodeConst23.y ), 0.001 );
			nodeVar40 = vec3<f32>( 0.0, 0.0, 0.0 );
			nodeVar41 = 0.0;
			let nodeConst41 = floor( nodeConst38 );
			let nodeConst42 = ( ( ( nodeConst41 + vec2<f32>( 0.0, 0.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst23 );
			nodeVar43 = textureDimensions( nodeUniform15, u32( 0 ) );
			nodeVar42 = textureLoad( nodeUniform15, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst42 ) * vec2<f32>( nodeVar43 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar43 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst43 = nodeVar42;
			let nodeConst44 = fract( nodeConst38 );
			let nodeConst45 = ( ( ( 1.0 - nodeConst44.x ) * ( 1.0 - nodeConst44.y ) ) * f32( ( ( ! ( nodeConst43 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform16.x * object.nodeUniform16.y ) / ( ( ( object.nodeUniform16.y - object.nodeUniform16.x ) * nodeConst43 ) - object.nodeUniform16.y ) ) - ( nodeConst27 + dot( nodeConst37, ( vec2<f32>( 0.0, 0.0 ) - nodeConst44 ) ) ) ) ) <= nodeConst40 ) ) ) );
			nodeVar44 = textureSample( nodeUniform17, nodeUniform17_sampler, nodeConst42 );
			nodeVar40 = ( nodeVar40 + ( nodeVar44.xyz * vec3<f32>( nodeConst45 ) ) );
			nodeVar41 = ( nodeVar41 + nodeConst45 );
			let nodeConst46 = ( ( ( nodeConst41 + vec2<f32>( 1.0, 0.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst23 );
			nodeVar45 = textureLoad( nodeUniform15, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst46 ) * vec2<f32>( nodeVar43 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar43 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst47 = nodeVar45;
			let nodeConst48 = ( ( nodeConst44.x * ( 1.0 - nodeConst44.y ) ) * f32( ( ( ! ( nodeConst47 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform16.x * object.nodeUniform16.y ) / ( ( ( object.nodeUniform16.y - object.nodeUniform16.x ) * nodeConst47 ) - object.nodeUniform16.y ) ) - ( nodeConst27 + dot( nodeConst37, ( vec2<f32>( 1.0, 0.0 ) - nodeConst44 ) ) ) ) ) <= nodeConst40 ) ) ) );
			nodeVar46 = textureSample( nodeUniform17, nodeUniform17_sampler, nodeConst46 );
			nodeVar40 = ( nodeVar40 + ( nodeVar46.xyz * vec3<f32>( nodeConst48 ) ) );
			nodeVar41 = ( nodeVar41 + nodeConst48 );
			let nodeConst49 = ( ( ( nodeConst41 + vec2<f32>( 0.0, 1.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst23 );
			nodeVar47 = textureLoad( nodeUniform15, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst49 ) * vec2<f32>( nodeVar43 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar43 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst50 = nodeVar47;
			let nodeConst51 = ( ( ( 1.0 - nodeConst44.x ) * nodeConst44.y ) * f32( ( ( ! ( nodeConst50 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform16.x * object.nodeUniform16.y ) / ( ( ( object.nodeUniform16.y - object.nodeUniform16.x ) * nodeConst50 ) - object.nodeUniform16.y ) ) - ( nodeConst27 + dot( nodeConst37, ( vec2<f32>( 0.0, 1.0 ) - nodeConst44 ) ) ) ) ) <= nodeConst40 ) ) ) );
			nodeVar48 = textureSample( nodeUniform17, nodeUniform17_sampler, nodeConst49 );
			nodeVar40 = ( nodeVar40 + ( nodeVar48.xyz * vec3<f32>( nodeConst51 ) ) );
			nodeVar41 = ( nodeVar41 + nodeConst51 );
			let nodeConst52 = ( ( ( nodeConst41 + vec2<f32>( 1.0, 1.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst23 );
			nodeVar49 = textureLoad( nodeUniform15, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst52 ) * vec2<f32>( nodeVar43 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar43 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst53 = nodeVar49;
			let nodeConst54 = ( ( nodeConst44.x * nodeConst44.y ) * f32( ( ( ! ( nodeConst53 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform16.x * object.nodeUniform16.y ) / ( ( ( object.nodeUniform16.y - object.nodeUniform16.x ) * nodeConst53 ) - object.nodeUniform16.y ) ) - ( nodeConst27 + dot( nodeConst37, ( vec2<f32>( 1.0, 1.0 ) - nodeConst44 ) ) ) ) ) <= nodeConst40 ) ) ) );
			nodeVar50 = textureSample( nodeUniform17, nodeUniform17_sampler, nodeConst52 );
			nodeVar40 = ( nodeVar40 + ( nodeVar50.xyz * vec3<f32>( nodeConst54 ) ) );
			nodeVar41 = ( nodeVar41 + nodeConst54 );

			if ( nodeConst39 ) {

				nodeVar51 = vec4<f32>( ( nodeVar40 / vec3<f32>( max( nodeVar41, 0.000001 ) ) ), nodeVar41 );

			} else {

				nodeVar51 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

			}

			let nodeConst55 = nodeVar51;
			nodeVar52 = ( 1.0 - ( nodeVar25 / object.nodeUniform4 ) );
			let nodeConst56 = ( nodeVar52 * nodeVar52 );
			nodeVar16 = vec4<f32>( ( ( nodeConst55.xyz * vec3<f32>( nodeConst55.w ) ) * vec3<f32>( nodeConst56 ) ), ( nodeConst55.w * min( nodeConst56, 1.0 ) ) );
			

		}

		

	}

	nodeVar53 = max( dot( nodeVar16.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 0.0001 );
	nodeVar54 = ( nodeVar16.xyz * vec3<f32>( min( ( object.nodeUniform18 / nodeVar53 ), 1.0 ) ) );
	nodeVar16.x = nodeVar54[ 0 ];
	nodeVar16.y = nodeVar54[ 1 ];
	nodeVar16.z = nodeVar54[ 2 ];
	nodeVar55 = ( nodeVar16.xyz * vec3<f32>( object.nodeUniform19 ) );
	nodeVar16.x = nodeVar55[ 0 ];
	nodeVar16.y = nodeVar55[ 1 ];
	nodeVar16.z = nodeVar55[ 2 ];
	nodeVar16.w = ( nodeVar16.w * object.nodeUniform19 );

	// result

	output.color = max( nodeVar16, vec4<f32>( 0.0 ) );

	return output;

}
