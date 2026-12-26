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
@binding( 6 ) @group( 0 ) var nodeUniform5_sampler : sampler;
@binding( 7 ) @group( 0 ) var nodeUniform5 : texture_2d<f32>;
@binding( 8 ) @group( 0 ) var nodeUniform8_sampler : sampler;
@binding( 9 ) @group( 0 ) var nodeUniform8 : texture_2d<f32>;
@binding( 10 ) @group( 0 ) var nodeUniform10_sampler : sampler;
@binding( 11 ) @group( 0 ) var nodeUniform10 : texture_2d<f32>;
@binding( 12 ) @group( 0 ) var nodeUniform11_sampler : sampler;
@binding( 13 ) @group( 0 ) var nodeUniform11 : texture_2d<f32>;

struct objectStruct {
	nodeUniform2 : mat4x4<f32>,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform6 : vec2<f32>,
	nodeUniform7 : f32,
	nodeUniform9 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : mat4x4<f32>,
	nodeUniform18 : f32,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform21 : f32,
	nodeUniform22 : f32,
	nodeUniform23 : u32,
	nodeUniform24 : f32
};
@binding( 3 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec2<u32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar9 : f32;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : bool;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : bool;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : vec3<f32>;
var<private> nodeVar44 : vec3<f32>;
var<private> nodeVar45 : vec4<f32>;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : vec2<f32>;
var<private> nodeVar49 : vec2<f32>;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : vec2<f32>;
var<private> nodeVar52 : vec2<f32>;
var<private> nodeVar53 : vec4<f32>;
var<private> nodeVar54 : vec4<f32>;
var<private> nodeVar55 : vec4<f32>;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : vec4<f32>;
var<private> nodeVar59 : vec4<f32>;
var<private> nodeVar60 : f32;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec4<f32>;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : f32;
var<private> nodeVar65 : bool;
var<private> nodeVar66 : f32;
var<private> nodeVar67 : f32;
var<private> nodeVar68 : vec4<f32>;
var<private> nodeVar69 : f32;
var<private> nodeVar70 : StructType0;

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


fn fn148 ( viewZ : f32, tanHalfFovY : f32 ) -> f32 {

	


	return ( ( 2.0 * viewZ ) * tanHalfFovY );

}


fn fn149 ( worldRayLength : f32, viewZ : f32, tanHalfFovY : f32 ) -> f32 {

	


	return clamp( ( worldRayLength / max( fn148( viewZ, tanHalfFovY ), 0.000001 ) ), 0.0, 1.0 );

}


fn fn151 ( N : vec3<f32>, V : vec3<f32>, roughness : f32 ) -> vec3<f32> {

	


	return normalize( mix( N, reflect( ( - V ), N ), ( 1.0 - roughness ) ) );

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


fn fn156 ( r : f32 ) -> mat2x2<f32> {

	

	let nodeConst0 = ( ( r * 2.0 ) * 3.141592653589793 );

	return mat2x2<f32>( cos( nodeConst0 ), ( - sin( nodeConst0 ) ), sin( nodeConst0 ), cos( nodeConst0 ) );

}


fn fn30 ( viewPosition : vec3<f32>, projectionMatrix : mat4x4<f32> ) -> vec2<f32> {

	var nodeVar0 : vec2<f32>;

	let nodeConst0 = ( projectionMatrix * vec4<f32>( viewPosition, 1.0 ) );
	nodeVar0 = ( ( ( nodeConst0.xy / vec2<f32>( nodeConst0.w ) ) * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) );

	return vec2<f32>( nodeVar0.x, ( 1.0 - nodeVar0.y ) );

}


fn fn145 ( a : vec3<f32>, b : vec3<f32>, compressLuma : f32 ) -> f32 {

	

	let nodeConst0 = vec3<f32>( dot( a, vec3<f32>( 0.25, 0.5, 0.25 ) ), ( a.x - a.z ), ( a.y - ( ( a.x + a.z ) * 0.5 ) ) );
	let nodeConst1 = vec3<f32>( dot( b, vec3<f32>( 0.25, 0.5, 0.25 ) ), ( b.x - b.z ), ( b.y - ( ( b.x + b.z ) * 0.5 ) ) );

	return ( abs( ( mix( nodeConst0.x, log( ( nodeConst0.x + 1.0 ) ), compressLuma ) - mix( nodeConst1.x, log( ( nodeConst1.x + 1.0 ) ), compressLuma ) ) ) + ( length( vec2<f32>( ( nodeConst0.y - nodeConst1.y ), ( nodeConst0.z - nodeConst1.z ) ) ) * 2.0 ) );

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
		nodeVar5 = textureSample( nodeUniform5, nodeUniform5_sampler, nodeVarying0 );
		nodeVar6 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeVarying0 );
		let nodeConst6 = vec2<f32>( nodeVar5.w, nodeVar6.w );
		nodeVar7 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );
		let nodeConst7 = tsl_mod_vec2( ( floor( ( nodeVarying0 * object.nodeUniform6 ) ) + floor( ( ( vec2<f32>( ( ( vec2<u32>( 3242174889u, 2447445414u ) * vec2<u32>( u32( ( i32( object.nodeUniform7 ) + 83 ) ) ) ) >> vec2<u32>( 8u, 8u ) ) ) * vec2<f32>( 5.960464477539063e-8 ) ) * vec2<f32>( 32.0 ) ) ) ), vec2<f32>( 32.0 ) );
		let nodeConst8 = ( ( ( nodeConst7.x * 0.7548776662466927 ) + ( nodeConst7.y * 0.5698402909980532 ) ) + 83.0 );
		nodeVar7 = vec4<f32>( fract( ( ( nodeConst8 * 1.324717957244746 ) * 0.7548776662466927 ) ), fract( ( ( nodeConst8 * 2.649435914489492 ) * 0.5698402909980532 ) ), fract( ( ( nodeConst8 * 3.974153871734238 ) * 0.419875421 ) ), fract( ( ( nodeConst8 * 5.298871828978984 ) * 0.43015970900194667 ) ) );
		var nodeVar8 : vec4<f32> = nodeVar7;
		nodeVar9 = textureSample( nodeUniform8, nodeUniform8_sampler, nodeVarying0 ).x;
		let nodeConst9 = nodeVar9;
		let nodeConst10 = ( 1.0 / nodeConst9 );
		var nodeVar10 : f32 = fn147( nodeConst10, ( 1.0 - object.nodeUniform9 ) );
		nodeVar11 = textureSample( nodeUniform10, nodeUniform10_sampler, nodeVarying0 );
		let nodeConst11 = max( nodeVar11, vec4<f32>( 0.0 ) );
		nodeVar12 = 1.0;
		nodeVar13 = 0.0;
		nodeVar14 = 0.0;
		nodeVar15 = false;
		nodeVar16 = 0.0;
		nodeVar17 = 0.0;
		nodeVar18 = 0.0;
		nodeVar19 = 0.0;
		nodeVar20 = 0.0;
		nodeVar21 = false;
		nodeVar22 = textureSample( nodeUniform11, nodeUniform11_sampler, nodeVarying0 );
		nodeVar23 = max( nodeVar22.x, 0.0 );

		if ( ( nodeVar23 > 1000.0 ) ) {

			nodeVar23 = 0.25;
			nodeVar21 = true;
			

		}

		let nodeConst12 = ( 1.0 / ( nodeVar23 + 0.001 ) );
		nodeVar16 = ( nodeVar16 + ( nodeVar23 * nodeConst12 ) );
		nodeVar17 = ( nodeVar17 + nodeConst12 );

		if ( ( object.nodeUniform12 > 0.0 ) ) {

			nodeVar20 = ( nodeVar20 + 1.0 );
			let nodeConst13 = dot( nodeConst11.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
			let nodeConst14 = ( nodeConst13 - nodeVar18 );
			nodeVar18 = ( nodeVar18 + ( nodeConst14 / nodeVar20 ) );
			nodeVar19 = ( nodeVar19 + ( nodeConst14 * ( nodeConst13 - nodeVar18 ) ) );
			

		}

		let nodeConst15 = ( nodeVarying0 + ( vec2<f32>( -1.0, 0.0 ) / object.nodeUniform6 ) );
		nodeVar24 = textureSample( nodeUniform10, nodeUniform10_sampler, nodeConst15 );
		let nodeConst16 = max( nodeVar24, vec4<f32>( 0.0 ) );
		nodeVar25 = textureSample( nodeUniform11, nodeUniform11_sampler, nodeConst15 );
		nodeVar26 = max( nodeVar25.x, 0.0 );

		if ( ( nodeVar26 > 1000.0 ) ) {

			nodeVar26 = 0.25;
			nodeVar21 = true;
			

		}

		let nodeConst17 = ( 1.0 / ( nodeVar26 + 0.001 ) );
		nodeVar16 = ( nodeVar16 + ( nodeVar26 * nodeConst17 ) );
		nodeVar17 = ( nodeVar17 + nodeConst17 );

		if ( ( object.nodeUniform12 > 0.0 ) ) {

			nodeVar20 = ( nodeVar20 + 1.0 );
			let nodeConst18 = dot( nodeConst16.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
			let nodeConst19 = ( nodeConst18 - nodeVar18 );
			nodeVar18 = ( nodeVar18 + ( nodeConst19 / nodeVar20 ) );
			nodeVar19 = ( nodeVar19 + ( nodeConst19 * ( nodeConst18 - nodeVar18 ) ) );
			

		}

		let nodeConst20 = ( nodeVarying0 + ( vec2<f32>( 1.0, 0.0 ) / object.nodeUniform6 ) );
		nodeVar27 = textureSample( nodeUniform10, nodeUniform10_sampler, nodeConst20 );
		let nodeConst21 = max( nodeVar27, vec4<f32>( 0.0 ) );
		nodeVar28 = textureSample( nodeUniform11, nodeUniform11_sampler, nodeConst20 );
		nodeVar29 = max( nodeVar28.x, 0.0 );

		if ( ( nodeVar29 > 1000.0 ) ) {

			nodeVar29 = 0.25;
			nodeVar21 = true;
			

		}

		let nodeConst22 = ( 1.0 / ( nodeVar29 + 0.001 ) );
		nodeVar16 = ( nodeVar16 + ( nodeVar29 * nodeConst22 ) );
		nodeVar17 = ( nodeVar17 + nodeConst22 );

		if ( ( object.nodeUniform12 > 0.0 ) ) {

			nodeVar20 = ( nodeVar20 + 1.0 );
			let nodeConst23 = dot( nodeConst21.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
			let nodeConst24 = ( nodeConst23 - nodeVar18 );
			nodeVar18 = ( nodeVar18 + ( nodeConst24 / nodeVar20 ) );
			nodeVar19 = ( nodeVar19 + ( nodeConst24 * ( nodeConst23 - nodeVar18 ) ) );
			

		}

		let nodeConst25 = ( nodeVarying0 + ( vec2<f32>( 0.0, -1.0 ) / object.nodeUniform6 ) );
		nodeVar30 = textureSample( nodeUniform10, nodeUniform10_sampler, nodeConst25 );
		let nodeConst26 = max( nodeVar30, vec4<f32>( 0.0 ) );
		nodeVar31 = textureSample( nodeUniform11, nodeUniform11_sampler, nodeConst25 );
		nodeVar32 = max( nodeVar31.x, 0.0 );

		if ( ( nodeVar32 > 1000.0 ) ) {

			nodeVar32 = 0.25;
			nodeVar21 = true;
			

		}

		let nodeConst27 = ( 1.0 / ( nodeVar32 + 0.001 ) );
		nodeVar16 = ( nodeVar16 + ( nodeVar32 * nodeConst27 ) );
		nodeVar17 = ( nodeVar17 + nodeConst27 );

		if ( ( object.nodeUniform12 > 0.0 ) ) {

			nodeVar20 = ( nodeVar20 + 1.0 );
			let nodeConst28 = dot( nodeConst26.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
			let nodeConst29 = ( nodeConst28 - nodeVar18 );
			nodeVar18 = ( nodeVar18 + ( nodeConst29 / nodeVar20 ) );
			nodeVar19 = ( nodeVar19 + ( nodeConst29 * ( nodeConst28 - nodeVar18 ) ) );
			

		}

		let nodeConst30 = ( nodeVarying0 + ( vec2<f32>( 0.0, 1.0 ) / object.nodeUniform6 ) );
		nodeVar33 = textureSample( nodeUniform10, nodeUniform10_sampler, nodeConst30 );
		let nodeConst31 = max( nodeVar33, vec4<f32>( 0.0 ) );
		nodeVar34 = textureSample( nodeUniform11, nodeUniform11_sampler, nodeConst30 );
		nodeVar35 = max( nodeVar34.x, 0.0 );

		if ( ( nodeVar35 > 1000.0 ) ) {

			nodeVar35 = 0.25;
			nodeVar21 = true;
			

		}

		let nodeConst32 = ( 1.0 / ( nodeVar35 + 0.001 ) );
		nodeVar16 = ( nodeVar16 + ( nodeVar35 * nodeConst32 ) );
		nodeVar17 = ( nodeVar17 + nodeConst32 );

		if ( ( object.nodeUniform12 > 0.0 ) ) {

			nodeVar20 = ( nodeVar20 + 1.0 );
			let nodeConst33 = dot( nodeConst31.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
			let nodeConst34 = ( nodeConst33 - nodeVar18 );
			nodeVar18 = ( nodeVar18 + ( nodeConst34 / nodeVar20 ) );
			nodeVar19 = ( nodeVar19 + ( nodeConst34 * ( nodeConst33 - nodeVar18 ) ) );
			

		}

		let nodeConst35 = vec4<f32>( ( nodeVar16 / nodeVar17 ), nodeVar18, sqrt( ( nodeVar19 / max( nodeVar20, 1.0 ) ) ), f32( nodeVar21 ) );
		nodeVar12 = nodeConst35.x;
		nodeVar13 = nodeConst35.y;
		nodeVar14 = nodeConst35.z;
		nodeVar15 = ( nodeConst35.w > 0.5 );
		let nodeConst36 = tan( ( object.nodeUniform13 * 0.5 ) );
		let nodeConst37 = fn149( nodeVar12, abs( nodeConst5.z ), nodeConst36 );
		nodeVar36 = nodeConst3;
		nodeVar37 = 1.0;
		nodeVar38 = nodeConst10;
		nodeVar39 = 1.0;
		nodeVar40 = nodeConst11;
		nodeVar41 = 1.0;
		nodeVar42 = ( object.nodeUniform14 * 0.1 );
		nodeVar42 = ( nodeVar42 * ( nodeVar12 * abs( nodeConst5.z ) ) );
		nodeVar42 = ( nodeVar42 * max( sqrt( nodeConst6.y ), 0.01 ) );
		let nodeConst38 = ( 1.0 - nodeVar10 );
		nodeVar42 = ( nodeVar42 * mix( 1.0, 0.001, nodeConst38 ) );
		nodeVar43 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar44 = vec3<f32>( 0.0, 0.0, 0.0 );
		let nodeConst39 = reflect( ( - fn151( nodeConst1, ( - normalize( nodeConst5 ) ), nodeConst6.y ) ), nodeConst1 );
		let nodeConst40 = normalize( cross( nodeConst1, nodeConst39 ) );
		nodeVar43 = ( nodeConst40 * vec3<f32>( mix( 1.0, nodeConst6.y, clamp( ( acos( abs( nodeConst1.z ) ) / 1.5707963267948966 ), 0.0, 1.0 ) ) ) );
		nodeVar44 = cross( nodeConst39, nodeConst40 );
		nodeVar43 = ( nodeVar43 * vec3<f32>( nodeVar42 ) );
		nodeVar44 = ( nodeVar44 * vec3<f32>( nodeVar42 ) );
		nodeVar45 = textureSample( nodeUniform5, nodeUniform5_sampler, nodeVarying0 );
		let nodeConst41 = nodeVar45.xyz;
		nodeVar46 = 1.0;
		nodeVar47 = vec2<f32>( 0.0, 0.0 );
		var nodeVar48 : f32 = fn153( nodeConst6.y, nodeConst38, ( 1.0 - object.nodeUniform15 ) );
		let nodeConst42 = nodeVar48;

		for ( var i : i32 = 0; i < 8; i ++ ) {

			nodeVar49 = fn144( f32( i ), 1.0 );
			let nodeConst43 = normalize( nodeVar49 );

			if ( ( dot( nodeVar47, nodeVar47 ) > 0.001 ) ) {

				nodeVar50 = 1.0;

			} else {

				nodeVar50 = 0.0;

			}

			nodeVar51 = ( fn156( nodeVar8.x ) * ( mix( nodeConst43, normalize( max( nodeVar47, vec2<f32>( 0.000001 ) ) ), ( ( object.nodeUniform16 * nodeConst38 ) * nodeVar50 ) ) * vec2<f32>( ( length( nodeVar49 ) * nodeVar46 ) ) ) );
			nodeVar52 = fn30( ( nodeConst5 + ( ( nodeVar44 * vec3<f32>( nodeVar51.x ) ) + ( nodeVar43 * vec3<f32>( nodeVar51.y ) ) ) ), object.nodeUniform17 );
			nodeVar52 = clamp( ( vec2<f32>( 1.0 ) - abs( ( vec2<f32>( 1.0 ) - abs( nodeVar52 ) ) ) ), vec2<f32>( 0.0 ), vec2<f32>( 1.0 ) );
			nodeVar53 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeVar52 );
			let nodeConst44 = max( max( nodeVar53, vec4<f32>( 0.0 ) ), vec4<f32>( 0.0 ) );
			nodeVar54 = textureSample( nodeUniform10, nodeUniform10_sampler, nodeVar52 );
			nodeVar55 = max( max( nodeVar54, vec4<f32>( 0.0 ) ), vec4<f32>( 0.0 ) );
			nodeVar56 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVar52 ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst45 = ( object.nodeUniform4 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVar52.x, ( 1.0 - nodeVar52.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar56 ), 1.0 ) );
			let nodeConst46 = ( nodeConst45.xyz / vec3<f32>( nodeConst45.w ) );
			let nodeConst47 = abs( nodeConst46.z );
			nodeVar57 = 0.0;
			nodeVar57 = ( nodeVar57 + ( ( abs( ( dot( nodeVar55.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - dot( nodeConst11.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ) * object.nodeUniform18 ) * 10.0 ) );
			nodeVar58 = textureSample( nodeUniform5, nodeUniform5_sampler, nodeVar52 );
			nodeVar57 = ( nodeVar57 + ( ( fn145( nodeConst41, nodeVar58.xyz, 0.0 ) * object.nodeUniform19 ) * nodeConst6.x ) );
			nodeVar59 = textureSample( nodeUniform11, nodeUniform11_sampler, nodeVar52 );
			let nodeConst48 = max( nodeVar59.x, 0.0 );

			if ( ( ( nodeConst48 > 1000.0 ) && nodeVar15 ) ) {

				nodeVar60 = 1.0;

			} else {

				nodeVar60 = ( ( abs( ( nodeConst37 - fn149( nodeConst48, nodeConst47, nodeConst36 ) ) ) * object.nodeUniform20 ) / abs( nodeConst5.z ) );

			}

			nodeVar57 = ( nodeVar57 + nodeVar60 );
			nodeVar61 = textureSample( nodeUniform5, nodeUniform5_sampler, nodeVar52 );
			nodeVar62 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeVar52 );
			nodeVar57 = ( nodeVar57 + ( abs( ( nodeConst6.y - vec2<f32>( nodeVar61.w, nodeVar62.w ).y ) ) * object.nodeUniform21 ) );
			nodeVar63 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeVar52 );
			nodeVar64 = ( exp( ( - ( ( nodeVar57 * nodeConst38 ) + ( fn155( nodeConst5, nodeConst46, nodeConst1 ) * ( ( ( object.nodeUniform22 * 500.0 ) * abs( nodeConst1.z ) ) / abs( nodeConst5.z ) ) ) ) ) ) * fn154( nodeConst2, normalize( ( vec4<f32>( ( ( nodeVar63.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), 0.0 ) * object.nodeUniform2 ).xyz ), nodeConst42 ) );
			nodeVar46 = mix( nodeVar46, nodeVar64, object.nodeUniform16 );
			nodeVar47 = mix( nodeVar47, ( nodeConst43 * vec2<f32>( ( nodeVar64 - 0.5 ) ) ), 0.5 );
			nodeVar64 = ( nodeVar64 * mix( ( 1.0 / ( pow( dot( nodeVar55.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 2.0 ) + 0.01 ) ), 1.0, min( ( nodeConst10 / 5.0 ), 1.0 ) ) );
			nodeVar40 = ( nodeVar40 + ( nodeVar55 * vec4<f32>( nodeVar64 ) ) );
			nodeVar41 = ( nodeVar41 + nodeVar64 );
			nodeVar36 = ( nodeVar36 + ( nodeConst44 * vec4<f32>( nodeVar64 ) ) );
			nodeVar37 = ( nodeVar37 + nodeVar64 );
			nodeVar65 = bool( object.nodeUniform23 );

			if ( nodeVar65 ) {

				nodeVar66 = textureSample( nodeUniform8, nodeUniform8_sampler, nodeVar52 ).x;
				let nodeConst49 = max( nodeVar66, 0.000001 );

				if ( ( nodeConst49 > nodeConst9 ) ) {

					nodeVar67 = ( nodeVar64 * 0.33 );

				} else {

					nodeVar67 = 0.0;

				}

				nodeVar38 = ( nodeVar38 + ( ( 1.0 / nodeConst49 ) * nodeVar67 ) );
				nodeVar39 = ( nodeVar39 + nodeVar67 );
				

			}


		}

		nodeVar36 = ( nodeVar36 / vec4<f32>( max( nodeVar37, 0.000001 ) ) );
		nodeVar36 = max( nodeVar36, vec4<f32>( 0.000001 ) );
		nodeVar40 = ( nodeVar40 / vec4<f32>( max( nodeVar41, 0.000001 ) ) );
		let nodeConst50 = ( 1.0 / max( ( nodeVar38 / max( nodeVar39, 0.000001 ) ), 0.000001 ) );
		let nodeConst51 = ( nodeVar14 / max( nodeVar13, 0.0001 ) );
		let nodeConst52 = ( nodeConst50 * ( 1.0 - clamp( ( ( nodeConst51 * object.nodeUniform12 ) * ( 1.0 - nodeConst50 ) ), 0.0, 0.9 ) ) );
		let nodeConst53 = ( object.nodeUniform24 * mix( ( 1.0 - object.nodeUniform12 ), 1.0, smoothstep( 0.1, 2.0, nodeConst51 ) ) );
		let nodeConst54 = ( nodeConst52 / ( ( ( dot( nodeVar40.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * nodeConst53 ) * 10.0 ) + 1.0 ) );
		nodeVar68 = mix( nodeVar36, nodeVar40, ( nodeConst54 / max( ( ( ( 1.0 - nodeConst52 ) / ( ( ( dot( nodeVar36.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * nodeConst53 ) * 10.0 ) + 1.0 ) ) + nodeConst54 ), 0.000001 ) ) );
		nodeVar69 = nodeConst50;
		

	}

	nodeVar70 = StructType0( nodeVar68, nodeVar69 );
	output.m0 = nodeVar70.color;
	output.m1 = nodeVar70.frameWeight;

	// result

	return output;

}
