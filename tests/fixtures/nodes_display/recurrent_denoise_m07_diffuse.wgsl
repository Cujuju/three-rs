// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct StructType0 {
	color : vec4<f32>,
	frameWeight : f32
};

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : f32,
	
};
var<private> output : OutputType;

// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_depth_2d;
@binding( 1 ) @group( 0 ) var nodeUniform1_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform1 : texture_2d<f32>;
@binding( 4 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 5 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;

struct objectStruct {
	nodeUniform2 : mat4x4<f32>,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform5 : vec2<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : mat4x4<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : u32,
	nodeUniform17 : f32
};
@binding( 3 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec2<u32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : bool;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec3<f32>;
var<private> nodeVar27 : vec3<f32>;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : vec2<f32>;
var<private> nodeVar31 : vec2<f32>;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : vec2<f32>;
var<private> nodeVar34 : vec2<f32>;
var<private> nodeVar35 : vec4<f32>;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : vec4<f32>;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : bool;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : StructType0;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn tsl_mod_vec2( x : vec2f, y : vec2f ) -> vec2f { return x - y * floor( x / y ); }
fn fn146 ( x : f32, strength : f32 ) -> f32 {

	


	return ( 1.0 / pow( x, strength ) );

}


fn fn147 ( frameNum : f32, strength : f32 ) -> f32 {

	


	return max( fn146( frameNum, strength ), 0.05 );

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


fn fn152 ( roughness : f32, percent : f32 ) -> f32 {

	


	return ( ( roughness * roughness ) * sqrt( ( percent / max( ( 1.0 - percent ), 0.000001 ) ) ) );

}


fn fn153 ( roughness : f32, aggressivity : f32, invNormalPhi : f32 ) -> f32 {

	

	let nodeConst0 = ( 1.0 / max( atan( fn152( roughness, clamp( mix( ( invNormalPhi * invNormalPhi ), 0.0, sqrt( aggressivity ) ), 0.1, 0.99 ) ) ), 0.0058823529411764705 ) );

	return ( ( nodeConst0 * nodeConst0 ) * 8.0 );

}


fn fn144 ( i : f32, radius : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( i + 0.5 ) * 2.399827721492203 );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( ( radius * sqrt( ( ( i + 0.5 ) / 8.0 ) ) ) ) );

}


fn fn157 ( r : f32 ) -> mat2x2<f32> {

	

	let nodeConst0 = ( ( r * 2.0 ) * 3.141592653589793 );

	return mat2x2<f32>( cos( nodeConst0 ), ( - sin( nodeConst0 ) ), sin( nodeConst0 ), cos( nodeConst0 ) );

}


fn fn30 ( viewPosition : vec3<f32>, projectionMatrix : mat4x4<f32> ) -> vec2<f32> {

	var nodeVar0 : vec2<f32>;

	let nodeConst0 = ( projectionMatrix * vec4<f32>( viewPosition, 1.0 ) );
	nodeVar0 = ( ( ( nodeConst0.xy / vec2<f32>( nodeConst0.w ) ) * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) );

	return vec2<f32>( nodeVar0.x, ( 1.0 - nodeVar0.y ) );

}


fn fn150 ( aoVal : f32 ) -> f32 {

	


	return pow( aoVal, 0.1 );

}


fn fn155 ( position : vec3<f32>, nPosition : vec3<f32>, normal : vec3<f32> ) -> f32 {

	


	return abs( dot( ( position - nPosition ), normal ) );

}


fn fn154 ( viewNormal : vec3<f32>, nNormalV : vec3<f32>, lobeFalloff : f32 ) -> f32 {

	


	return exp( ( ( dot( viewNormal, nNormalV ) - 1.0 ) * lobeFalloff ) );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputType {

	// flow
	// code

	nodeVar1 = textureDimensions( nodeUniform0, u32( 0 ) );
	nodeVar0 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst0 = nodeVar0;

	if ( ( nodeConst0 >= 1.0 ) ) {

		discard;
		

	} else {

		nodeVar2 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeVarying0 );
		let nodeConst1 = ( ( nodeVar2.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) );
		let nodeConst2 = normalize( ( vec4<f32>( nodeConst1, 0.0 ) * object.nodeUniform2 ).xyz );
		nodeVar3 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeVarying0 );
		let nodeConst3 = max( max( nodeVar3, vec4<f32>( 0.0 ) ), vec4<f32>( 0.0 ) );
		let nodeConst4 = ( object.nodeUniform4 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVarying0.x, ( 1.0 - nodeVarying0.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst0 ), 1.0 ) );
		var nodeVar4 : vec3<f32> = ( nodeConst4.xyz / vec3<f32>( nodeConst4.w ) );
		let nodeConst5 = nodeVar4;
		const nodeConst6 = vec2<f32>( 0.0, 1.0 );
		nodeVar5 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );
		let nodeConst7 = tsl_mod_vec2( ( floor( ( nodeVarying0 * object.nodeUniform5 ) ) + floor( ( ( vec2<f32>( ( ( vec2<u32>( 3242174889u, 2447445414u ) * vec2<u32>( u32( ( i32( object.nodeUniform6 ) + 83 ) ) ) ) >> vec2<u32>( 8u, 8u ) ) ) * vec2<f32>( 5.960464477539063e-8 ) ) * vec2<f32>( 32.0 ) ) ) ), vec2<f32>( 32.0 ) );
		let nodeConst8 = ( ( ( nodeConst7.x * 0.7548776662466927 ) + ( nodeConst7.y * 0.5698402909980532 ) ) + 83.0 );
		nodeVar5 = vec4<f32>( fract( ( ( nodeConst8 * 1.324717957244746 ) * 0.7548776662466927 ) ), fract( ( ( nodeConst8 * 2.649435914489492 ) * 0.5698402909980532 ) ), fract( ( ( nodeConst8 * 3.974153871734238 ) * 0.419875421 ) ), fract( ( ( nodeConst8 * 5.298871828978984 ) * 0.43015970900194667 ) ) );
		var nodeVar6 : vec4<f32> = nodeVar5;
		const nodeConst9 = 1.0;
		let nodeConst10 = ( 1.0 / nodeConst9 );
		var nodeVar7 : f32 = fn147( nodeConst10, ( 1.0 - object.nodeUniform7 ) );
		nodeVar8 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeVarying0 );
		let nodeConst11 = max( nodeVar8, vec4<f32>( 0.0 ) );
		nodeVar9 = 0.0;
		nodeVar10 = 0.0;

		if ( ( object.nodeUniform8 > 0.0 ) ) {

			nodeVar11 = 0.0;
			nodeVar12 = 0.0;
			nodeVar13 = 0.0;
			nodeVar14 = false;

			if ( ( object.nodeUniform8 > 0.0 ) ) {

				nodeVar13 = ( nodeVar13 + 1.0 );
				let nodeConst12 = dot( nodeConst11.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
				let nodeConst13 = ( nodeConst12 - nodeVar11 );
				nodeVar11 = ( nodeVar11 + ( nodeConst13 / nodeVar13 ) );
				nodeVar12 = ( nodeVar12 + ( nodeConst13 * ( nodeConst12 - nodeVar11 ) ) );
				

			}

			nodeVar15 = textureSample( nodeUniform3, nodeUniform3_sampler, ( nodeVarying0 + ( vec2<f32>( -1.0, 0.0 ) / object.nodeUniform5 ) ) );
			let nodeConst14 = max( nodeVar15, vec4<f32>( 0.0 ) );

			if ( ( object.nodeUniform8 > 0.0 ) ) {

				nodeVar13 = ( nodeVar13 + 1.0 );
				let nodeConst15 = dot( nodeConst14.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
				let nodeConst16 = ( nodeConst15 - nodeVar11 );
				nodeVar11 = ( nodeVar11 + ( nodeConst16 / nodeVar13 ) );
				nodeVar12 = ( nodeVar12 + ( nodeConst16 * ( nodeConst15 - nodeVar11 ) ) );
				

			}

			nodeVar16 = textureSample( nodeUniform3, nodeUniform3_sampler, ( nodeVarying0 + ( vec2<f32>( 1.0, 0.0 ) / object.nodeUniform5 ) ) );
			let nodeConst17 = max( nodeVar16, vec4<f32>( 0.0 ) );

			if ( ( object.nodeUniform8 > 0.0 ) ) {

				nodeVar13 = ( nodeVar13 + 1.0 );
				let nodeConst18 = dot( nodeConst17.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
				let nodeConst19 = ( nodeConst18 - nodeVar11 );
				nodeVar11 = ( nodeVar11 + ( nodeConst19 / nodeVar13 ) );
				nodeVar12 = ( nodeVar12 + ( nodeConst19 * ( nodeConst18 - nodeVar11 ) ) );
				

			}

			nodeVar17 = textureSample( nodeUniform3, nodeUniform3_sampler, ( nodeVarying0 + ( vec2<f32>( 0.0, -1.0 ) / object.nodeUniform5 ) ) );
			let nodeConst20 = max( nodeVar17, vec4<f32>( 0.0 ) );

			if ( ( object.nodeUniform8 > 0.0 ) ) {

				nodeVar13 = ( nodeVar13 + 1.0 );
				let nodeConst21 = dot( nodeConst20.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
				let nodeConst22 = ( nodeConst21 - nodeVar11 );
				nodeVar11 = ( nodeVar11 + ( nodeConst22 / nodeVar13 ) );
				nodeVar12 = ( nodeVar12 + ( nodeConst22 * ( nodeConst21 - nodeVar11 ) ) );
				

			}

			nodeVar18 = textureSample( nodeUniform3, nodeUniform3_sampler, ( nodeVarying0 + ( vec2<f32>( 0.0, 1.0 ) / object.nodeUniform5 ) ) );
			let nodeConst23 = max( nodeVar18, vec4<f32>( 0.0 ) );

			if ( ( object.nodeUniform8 > 0.0 ) ) {

				nodeVar13 = ( nodeVar13 + 1.0 );
				let nodeConst24 = dot( nodeConst23.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
				let nodeConst25 = ( nodeConst24 - nodeVar11 );
				nodeVar11 = ( nodeVar11 + ( nodeConst25 / nodeVar13 ) );
				nodeVar12 = ( nodeVar12 + ( nodeConst25 * ( nodeConst24 - nodeVar11 ) ) );
				

			}

			let nodeConst26 = vec4<f32>( 1.0, nodeVar11, sqrt( ( nodeVar12 / max( nodeVar13, 1.0 ) ) ), f32( nodeVar14 ) );
			nodeVar9 = nodeConst26.y;
			nodeVar10 = nodeConst26.z;
			

		}

		nodeVar19 = nodeConst3;
		nodeVar20 = 1.0;
		nodeVar21 = nodeConst10;
		nodeVar22 = 1.0;
		nodeVar23 = nodeConst11;
		nodeVar24 = 1.0;
		let nodeConst27 = nodeConst11.w;
		nodeVar25 = ( object.nodeUniform9 * 0.1 );
		nodeVar25 = ( nodeVar25 * ( pow( nodeConst27, 2.0 ) * abs( nodeConst5.z ) ) );
		let nodeConst28 = ( 1.0 - nodeVar7 );
		nodeVar25 = ( nodeVar25 * mix( 1.0, 0.001, nodeConst28 ) );
		nodeVar26 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar27 = vec3<f32>( 0.0, 0.0, 0.0 );
		let nodeConst29 = fn10( nodeConst1 );
		nodeVar26 = nodeConst29[ 0u ];
		nodeVar27 = nodeConst29[ 1u ];
		nodeVar26 = ( nodeVar26 * vec3<f32>( nodeVar25 ) );
		nodeVar27 = ( nodeVar27 * vec3<f32>( nodeVar25 ) );
		nodeVar28 = 1.0;
		nodeVar29 = vec2<f32>( 0.0, 0.0 );
		var nodeVar30 : f32 = fn153( nodeConst6.y, nodeConst28, ( 1.0 - object.nodeUniform10 ) );
		let nodeConst30 = nodeVar30;

		for ( var i : i32 = 0; i < 8; i ++ ) {

			nodeVar31 = fn144( f32( i ), 1.0 );
			let nodeConst31 = normalize( nodeVar31 );

			if ( ( dot( nodeVar29, nodeVar29 ) > 0.001 ) ) {

				nodeVar32 = 1.0;

			} else {

				nodeVar32 = 0.0;

			}

			nodeVar33 = ( fn157( nodeVar6.x ) * ( mix( nodeConst31, normalize( max( nodeVar29, vec2<f32>( 0.000001 ) ) ), ( ( object.nodeUniform11 * nodeConst28 ) * nodeVar32 ) ) * vec2<f32>( ( length( nodeVar31 ) * nodeVar28 ) ) ) );
			nodeVar34 = fn30( ( nodeConst5 + ( ( nodeVar27 * vec3<f32>( nodeVar33.x ) ) + ( nodeVar26 * vec3<f32>( nodeVar33.y ) ) ) ), object.nodeUniform12 );
			nodeVar34 = clamp( ( vec2<f32>( 1.0 ) - abs( ( vec2<f32>( 1.0 ) - abs( nodeVar34 ) ) ) ), vec2<f32>( 0.0 ), vec2<f32>( 1.0 ) );
			nodeVar35 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeVar34 );
			let nodeConst32 = max( max( nodeVar35, vec4<f32>( 0.0 ) ), vec4<f32>( 0.0 ) );
			nodeVar36 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeVar34 );
			nodeVar37 = max( max( nodeVar36, vec4<f32>( 0.0 ) ), vec4<f32>( 0.0 ) );
			nodeVar38 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVar34 ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst33 = ( object.nodeUniform4 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVar34.x, ( 1.0 - nodeVar34.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar38 ), 1.0 ) );
			let nodeConst34 = ( nodeConst33.xyz / vec3<f32>( nodeConst33.w ) );
			nodeVar39 = 0.0;
			nodeVar39 = ( nodeVar39 + ( ( abs( ( dot( nodeVar37.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - dot( nodeConst11.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ) * object.nodeUniform13 ) * 10.0 ) );
			let nodeConst35 = fn150( nodeConst27 );
			nodeVar39 = ( nodeVar39 + ( ( ( nodeConst35 / ( ( nodeConst35 + fn150( nodeVar37.w ) ) + 0.05 ) ) * object.nodeUniform14 ) * nodeConst28 ) );
			nodeVar40 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeVar34 );
			nodeVar41 = ( exp( ( - ( ( nodeVar39 * nodeConst28 ) + ( fn155( nodeConst5, nodeConst34, nodeConst1 ) * ( ( ( object.nodeUniform15 * 500.0 ) * abs( nodeConst1.z ) ) / abs( nodeConst5.z ) ) ) ) ) ) * fn154( nodeConst2, normalize( ( vec4<f32>( ( ( nodeVar40.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform2 ).xyz ), nodeConst30 ) );
			nodeVar28 = mix( nodeVar28, nodeVar41, object.nodeUniform11 );
			nodeVar29 = mix( nodeVar29, ( nodeConst31 * vec2<f32>( ( nodeVar41 - 0.5 ) ) ), 0.5 );
			nodeVar41 = ( nodeVar41 * mix( ( 1.0 / ( pow( dot( nodeVar37.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 2.0 ) + 0.01 ) ), 1.0, min( ( nodeConst10 / 5.0 ), 1.0 ) ) );
			nodeVar23 = ( nodeVar23 + ( nodeVar37 * vec4<f32>( nodeVar41 ) ) );
			nodeVar24 = ( nodeVar24 + nodeVar41 );
			nodeVar19 = ( nodeVar19 + ( nodeConst32 * vec4<f32>( nodeVar41 ) ) );
			nodeVar20 = ( nodeVar20 + nodeVar41 );
			nodeVar42 = bool( object.nodeUniform16 );

			if ( nodeVar42 ) {

				let nodeConst36 = max( 1.0, 0.000001 );

				if ( ( nodeConst36 > nodeConst9 ) ) {

					nodeVar43 = ( nodeVar41 * 0.33 );

				} else {

					nodeVar43 = 0.0;

				}

				nodeVar21 = ( nodeVar21 + ( ( 1.0 / nodeConst36 ) * nodeVar43 ) );
				nodeVar22 = ( nodeVar22 + nodeVar43 );
				

			}


		}

		nodeVar19 = ( nodeVar19 / vec4<f32>( max( nodeVar20, 0.000001 ) ) );
		nodeVar19 = max( nodeVar19, vec4<f32>( 0.000001 ) );
		nodeVar23 = ( nodeVar23 / vec4<f32>( max( nodeVar24, 0.000001 ) ) );
		let nodeConst37 = ( 1.0 / max( ( nodeVar21 / max( nodeVar22, 0.000001 ) ), 0.000001 ) );
		let nodeConst38 = ( nodeVar10 / max( nodeVar9, 0.0001 ) );
		let nodeConst39 = ( nodeConst37 * ( 1.0 - clamp( ( ( nodeConst38 * object.nodeUniform8 ) * ( 1.0 - nodeConst37 ) ), 0.0, 0.9 ) ) );
		let nodeConst40 = ( object.nodeUniform17 * mix( ( 1.0 - object.nodeUniform8 ), 1.0, smoothstep( 0.1, 2.0, nodeConst38 ) ) );
		let nodeConst41 = ( nodeConst39 / ( ( ( dot( nodeVar23.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * nodeConst40 ) * 10.0 ) + 1.0 ) );
		nodeVar44 = mix( nodeVar19, nodeVar23, ( nodeConst41 / max( ( ( ( 1.0 - nodeConst39 ) / ( ( ( dot( nodeVar19.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * nodeConst40 ) * 10.0 ) + 1.0 ) ) + nodeConst41 ), 0.000001 ) ) );
		nodeVar45 = nodeConst37;
		

	}

	nodeVar46 = StructType0( nodeVar44, nodeVar45 );
	output.m0 = nodeVar46.color;
	output.m1 = nodeVar46.frameWeight;

	// result

	return output;

}
