// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct StructType0 {
	m0 : vec4<f32>,
	m1 : vec4<f32>,
	m2 : vec4<f32>,
	m3 : vec4<f32>
};

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : vec4<f32>,
	@location( 2 ) m2 : vec4<f32>,
	@location( 3 ) m3 : vec4<f32>,
	
};
var<private> output : OutputType;

// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform1 : texture_depth_2d;
@binding( 2 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 3 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;
@binding( 4 ) @group( 0 ) var nodeUniform4_sampler : sampler;
@binding( 5 ) @group( 0 ) var nodeUniform4 : texture_2d<f32>;
@binding( 6 ) @group( 0 ) var nodeUniform5_sampler : sampler;
@binding( 7 ) @group( 0 ) var nodeUniform5 : texture_2d<f32>;
@binding( 8 ) @group( 0 ) var nodeUniform9_sampler : sampler;
@binding( 9 ) @group( 0 ) var nodeUniform9 : texture_2d<f32>;
@binding( 10 ) @group( 0 ) var nodeUniform12_sampler : sampler;
@binding( 11 ) @group( 0 ) var nodeUniform12 : texture_2d<f32>;
@binding( 12 ) @group( 0 ) var nodeUniform13_sampler : sampler;
@binding( 13 ) @group( 0 ) var nodeUniform13 : texture_2d<f32>;
@binding( 14 ) @group( 0 ) var nodeUniform15_sampler : sampler;
@binding( 15 ) @group( 0 ) var nodeUniform15 : texture_2d<f32>;
@binding( 16 ) @group( 0 ) var nodeUniform16_sampler : sampler;
@binding( 17 ) @group( 0 ) var nodeUniform16 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec2<f32>,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform6 : u32,
	nodeUniform7 : mat4x4<f32>,
	nodeUniform8 : mat4x4<f32>,
	nodeUniform10 : vec2<f32>,
	nodeUniform11 : mat4x4<f32>,
	nodeUniform14 : mat4x4<f32>,
	nodeUniform17 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : vec4<f32>;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : bool;
var<private> nodeVar38 : vec3<f32>;
var<private> nodeVar39 : vec3<f32>;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : vec2<f32>;
var<private> nodeVar42 : vec4<f32>;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : vec2<f32>;
var<private> nodeVar47 : vec2<i32>;
var<private> nodeVar48 : vec2<f32>;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : vec4<f32>;
var<private> nodeVar51 : vec4<f32>;
var<private> nodeVar52 : f32;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : f32;
var<private> nodeVar55 : vec3<f32>;
var<private> nodeVar56 : vec3<f32>;
var<private> nodeVar57 : vec2<i32>;
var<private> nodeVar58 : vec2<f32>;
var<private> nodeVar59 : vec2<f32>;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec3<f32>;
var<private> nodeVar63 : f32;
var<private> nodeVar64 : f32;
var<private> nodeVar65 : vec3<f32>;
var<private> nodeVar66 : f32;
var<private> nodeVar67 : f32;
var<private> nodeVar68 : f32;
var<private> nodeVar69 : vec4<f32>;
var<private> nodeVar70 : vec4<f32>;
var<private> nodeVar71 : vec4<f32>;
var<private> nodeVar72 : vec2<i32>;
var<private> nodeVar73 : vec2<f32>;
var<private> nodeVar74 : vec2<f32>;
var<private> nodeVar75 : vec4<f32>;
var<private> nodeVar76 : vec4<f32>;
var<private> nodeVar77 : vec3<f32>;
var<private> nodeVar78 : f32;
var<private> nodeVar79 : f32;
var<private> nodeVar80 : vec3<f32>;
var<private> nodeVar81 : f32;
var<private> nodeVar82 : f32;
var<private> nodeVar83 : f32;
var<private> nodeVar84 : vec4<f32>;
var<private> nodeVar85 : vec4<f32>;
var<private> nodeVar86 : vec4<f32>;
var<private> nodeVar87 : vec2<i32>;
var<private> nodeVar88 : vec2<f32>;
var<private> nodeVar89 : vec2<f32>;
var<private> nodeVar90 : vec4<f32>;
var<private> nodeVar91 : vec4<f32>;
var<private> nodeVar92 : vec3<f32>;
var<private> nodeVar93 : f32;
var<private> nodeVar94 : f32;
var<private> nodeVar95 : vec3<f32>;
var<private> nodeVar96 : f32;
var<private> nodeVar97 : f32;
var<private> nodeVar98 : f32;
var<private> nodeVar99 : vec4<f32>;
var<private> nodeVar100 : vec4<f32>;
var<private> nodeVar101 : vec4<f32>;
var<private> nodeVar102 : vec2<i32>;
var<private> nodeVar103 : vec2<f32>;
var<private> nodeVar104 : vec2<f32>;
var<private> nodeVar105 : vec4<f32>;
var<private> nodeVar106 : vec4<f32>;
var<private> nodeVar107 : vec3<f32>;
var<private> nodeVar108 : f32;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : vec3<f32>;
var<private> nodeVar111 : f32;
var<private> nodeVar112 : f32;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : vec4<f32>;
var<private> nodeVar115 : vec4<f32>;
var<private> nodeVar116 : vec4<f32>;
var<private> nodeVar117 : vec4<f32>;
var<private> nodeVar118 : vec4<f32>;
var<private> nodeVar119 : f32;
var<private> nodeVar120 : f32;
var<private> nodeVar121 : f32;
var<private> nodeVar122 : f32;
var<private> nodeVar123 : StructType0;
var<private> nodeVar124 : f32;
var<private> nodeVar125 : f32;
var<private> nodeVar126 : vec2<f32>;
var<private> nodeVar127 : f32;
var<private> nodeVar128 : f32;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	let nodeConst0 = vec2<i32>( fragCoord.xy );
	nodeVar0 = ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform0 );
	let nodeConst1 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
	let nodeConst2 = vec2<i32>( ( ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5 ) ) * nodeConst1 ) / object.nodeUniform0 ) );
	nodeVar1 = textureLoad( nodeUniform1, nodeConst2, u32( 0u ) );
	nodeVar2 = nodeVar1;
	let nodeConst3 = ( ( vec2<f32>( nodeConst2 ) + vec2<f32>( 0.5 ) ) / nodeConst1 );
	let nodeConst4 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst3.x, ( 1.0 - nodeConst3.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar2 ), 1.0 ) );

	if ( ( nodeVar2 >= 1.0 ) ) {

		nodeVar3 = 0.0;

	} else {

		nodeVar3 = 1.0;

	}

	let nodeConst5 = vec4<f32>( ( nodeConst4.xyz / vec3<f32>( nodeConst4.w ) ), nodeVar3 );
	nodeVar4 = nodeConst5;
	nodeVar5 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeConst3 );
	nodeVar6 = textureSample( nodeUniform4, nodeUniform4_sampler, nodeConst3 );
	let nodeConst6 = vec4<f32>( nodeVar5.xyz, nodeVar6.x );
	nodeVar7 = nodeConst6;
	nodeVar8 = textureLoad( nodeUniform5, nodeConst0, u32( 0u ) );
	nodeVar9 = vec4<f32>( nodeVar8.xyz, 1.0 );
	nodeVar10 = nodeVar9;
	nodeVar11 = nodeVar9.xyz;
	nodeVar12 = 0.0;
	nodeVar13 = 1.0;
	nodeVar14 = 1.0;
	nodeVar16 = textureSample( nodeUniform4, nodeUniform4_sampler, nodeVar0 );
	let nodeConst7 = nodeVar16.y;

	if ( ( ( nodeConst7 < 1000.0 ) && ( nodeConst7 > 0.0 ) ) ) {

		nodeVar15 = ( nodeConst7 / ( nodeConst7 + length( nodeVar4.xyz ) ) );

	} else {

		nodeVar15 = 1.0;

	}

	nodeVar14 = nodeVar15;
	let nodeConst8 = nodeVar14;
	nodeVar17 = 0.0;
	nodeVar18 = 0.0;
	nodeVar19 = nodeVar9;
	nodeVar20 = nodeVar9;
	nodeVar21 = textureLoad( nodeUniform5, clamp( ( nodeConst0 + vec2<i32>( 1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar22 = vec4<f32>( nodeVar21.xyz, 1.0 );
	let nodeConst9 = dot( nodeVar22.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar17 = ( nodeVar17 + nodeConst9 );
	nodeVar18 = ( nodeVar18 + ( nodeConst9 * nodeConst9 ) );
	nodeVar19 = min( nodeVar19, nodeVar22 );
	nodeVar20 = max( nodeVar20, nodeVar22 );
	nodeVar23 = textureLoad( nodeUniform5, clamp( ( nodeConst0 + vec2<i32>( -1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar24 = vec4<f32>( nodeVar23.xyz, 1.0 );
	let nodeConst10 = dot( nodeVar24.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar17 = ( nodeVar17 + nodeConst10 );
	nodeVar18 = ( nodeVar18 + ( nodeConst10 * nodeConst10 ) );
	nodeVar19 = min( nodeVar19, nodeVar24 );
	nodeVar20 = max( nodeVar20, nodeVar24 );
	nodeVar25 = textureLoad( nodeUniform5, clamp( ( nodeConst0 + vec2<i32>( 0, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar26 = vec4<f32>( nodeVar25.xyz, 1.0 );
	let nodeConst11 = dot( nodeVar26.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar17 = ( nodeVar17 + nodeConst11 );
	nodeVar18 = ( nodeVar18 + ( nodeConst11 * nodeConst11 ) );
	nodeVar19 = min( nodeVar19, nodeVar26 );
	nodeVar20 = max( nodeVar20, nodeVar26 );
	nodeVar27 = textureLoad( nodeUniform5, clamp( ( nodeConst0 + vec2<i32>( 0, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar28 = vec4<f32>( nodeVar27.xyz, 1.0 );
	let nodeConst12 = dot( nodeVar28.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar17 = ( nodeVar17 + nodeConst12 );
	nodeVar18 = ( nodeVar18 + ( nodeConst12 * nodeConst12 ) );
	nodeVar19 = min( nodeVar19, nodeVar28 );
	nodeVar20 = max( nodeVar20, nodeVar28 );
	nodeVar29 = textureLoad( nodeUniform5, clamp( ( nodeConst0 + vec2<i32>( 1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar30 = vec4<f32>( nodeVar29.xyz, 1.0 );
	let nodeConst13 = dot( nodeVar30.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar17 = ( nodeVar17 + nodeConst13 );
	nodeVar18 = ( nodeVar18 + ( nodeConst13 * nodeConst13 ) );
	nodeVar19 = min( nodeVar19, nodeVar30 );
	nodeVar20 = max( nodeVar20, nodeVar30 );
	nodeVar31 = textureLoad( nodeUniform5, clamp( ( nodeConst0 + vec2<i32>( -1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar32 = vec4<f32>( nodeVar31.xyz, 1.0 );
	let nodeConst14 = dot( nodeVar32.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar17 = ( nodeVar17 + nodeConst14 );
	nodeVar18 = ( nodeVar18 + ( nodeConst14 * nodeConst14 ) );
	nodeVar19 = min( nodeVar19, nodeVar32 );
	nodeVar20 = max( nodeVar20, nodeVar32 );
	nodeVar33 = textureLoad( nodeUniform5, clamp( ( nodeConst0 + vec2<i32>( 1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar34 = vec4<f32>( nodeVar33.xyz, 1.0 );
	let nodeConst15 = dot( nodeVar34.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar17 = ( nodeVar17 + nodeConst15 );
	nodeVar18 = ( nodeVar18 + ( nodeConst15 * nodeConst15 ) );
	nodeVar19 = min( nodeVar19, nodeVar34 );
	nodeVar20 = max( nodeVar20, nodeVar34 );
	nodeVar35 = textureLoad( nodeUniform5, clamp( ( nodeConst0 + vec2<i32>( -1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar36 = vec4<f32>( nodeVar35.xyz, 1.0 );
	let nodeConst16 = dot( nodeVar36.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar17 = ( nodeVar17 + nodeConst16 );
	nodeVar18 = ( nodeVar18 + ( nodeConst16 * nodeConst16 ) );
	nodeVar19 = min( nodeVar19, nodeVar36 );
	nodeVar20 = max( nodeVar20, nodeVar36 );
	let nodeConst17 = dot( nodeVar9.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar17 = ( nodeVar17 + nodeConst17 );
	nodeVar18 = ( nodeVar18 + ( nodeConst17 * nodeConst17 ) );
	nodeVar19 = min( nodeVar19, nodeVar9 );
	nodeVar20 = max( nodeVar20, nodeVar9 );
	nodeVar17 = ( nodeVar17 / 9.0 );
	nodeVar18 = ( nodeVar18 / 9.0 );
	nodeVar37 = bool( object.nodeUniform6 );

	if ( ( ( nodeVar4.w > 0.0 ) && nodeVar37 ) ) {

		nodeVar38 = ( object.nodeUniform7 * ( object.nodeUniform8 * vec4<f32>( nodeVar4.xyz, 1.0 ) ) ).xyz;
		nodeVar39 = normalize( ( object.nodeUniform7 * ( object.nodeUniform8 * vec4<f32>( nodeVar7.xyz, 0.0 ) ) ).xyz );
		nodeVar40 = textureSample( nodeUniform9, nodeUniform9_sampler, nodeConst3 );
		nodeVar41 = ( ( nodeVar0 - ( nodeVar40.xy * vec2<f32>( 0.5, -0.5 ) ) ) + object.nodeUniform10 );
		nodeVar42 = textureSample( nodeUniform4, nodeUniform4_sampler, nodeVar0 );
		nodeVar43 = nodeVar42.y;
		nodeVar44 = ( object.nodeUniform11 * ( object.nodeUniform7 * ( object.nodeUniform8 * vec4<f32>( ( nodeVar4.xyz + ( normalize( nodeVar4.xyz ) * vec3<f32>( nodeVar43 ) ) ), 1.0 ) ) ) );

		if ( ( ( ( nodeVar43 > 0.0 ) && ( nodeVar43 < 1000.0 ) ) && ( nodeVar44.w > 0.0 ) ) ) {

			nodeVar45 = 1.0;

		} else {

			nodeVar45 = 0.0;

		}

		nodeVar41 = mix( nodeVar41, ( ( ( nodeVar44.xy / vec2<f32>( nodeVar44.w ) ) * vec2<f32>( 0.5, -0.5 ) ) + vec2<f32>( 0.5 ) ), ( clamp( ( 1.0 - ( nodeVar7.w * 2.0 ) ), 0.0, 1.0 ) * nodeVar45 ) );
		nodeVar46 = ( ( nodeVar41 * object.nodeUniform0 ) - vec2<f32>( 0.5 ) );
		nodeVar47 = vec2<i32>( floor( nodeVar46 ) );
		nodeVar48 = ( nodeVar46 - floor( nodeVar46 ) );
		nodeVar49 = ( abs( nodeVar38.z ) * 0.02 );
		nodeVar50 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar51 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar52 = 0.0;
		nodeVar53 = 0.0;
		nodeVar54 = 0.0;
		nodeVar55 = vec3<f32>( 1000000000.0, 1000000000.0, 1000000000.0 );
		nodeVar56 = vec3<f32>( -1000000000.0, -1000000000.0, -1000000000.0 );
		nodeVar57 = ( nodeVar47 + vec2<i32>( 0, 0 ) );

		if ( ( ( ( ( nodeVar57.x >= 0 ) && ( nodeVar57.y >= 0 ) ) && ( nodeVar57.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar57.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar58 = textureLoad( nodeUniform12, nodeVar57, u32( 0u ) ).xy;
			nodeVar59 = nodeVar58;
			nodeVar60 = textureLoad( nodeUniform13, nodeVar57, u32( 0u ) );
			nodeVar61 = nodeVar60;
			nodeVar62 = vec3<f32>( nodeVar61.xy, ( ( 1.0 - abs( nodeVar61.xy.x ) ) - abs( nodeVar61.xy.y ) ) );

			if ( ( nodeVar62.x >= 0.0 ) ) {

				let nodeConst18 = max( ( - nodeVar62.z ), 0.0 );
				nodeVar63 = ( - nodeConst18 );

			} else {

				let nodeConst18 = max( ( - nodeVar62.z ), 0.0 );
				nodeVar63 = nodeConst18;

			}

			nodeVar62.x = ( nodeVar62.x + nodeVar63 );

			if ( ( nodeVar62.y >= 0.0 ) ) {

				let nodeConst18 = max( ( - nodeVar62.z ), 0.0 );
				nodeVar64 = ( - nodeConst18 );

			} else {

				let nodeConst18 = max( ( - nodeVar62.z ), 0.0 );
				nodeVar64 = nodeConst18;

			}

			nodeVar62.y = ( nodeVar62.y + nodeVar64 );
			nodeVar65 = vec3<f32>( nodeVar61.xy, ( ( 1.0 - abs( nodeVar61.xy.x ) ) - abs( nodeVar61.xy.y ) ) );

			if ( ( nodeVar65.x >= 0.0 ) ) {

				let nodeConst19 = max( ( - nodeVar65.z ), 0.0 );
				nodeVar66 = ( - nodeConst19 );

			} else {

				let nodeConst19 = max( ( - nodeVar65.z ), 0.0 );
				nodeVar66 = nodeConst19;

			}

			nodeVar65.x = ( nodeVar65.x + nodeVar66 );

			if ( ( nodeVar65.y >= 0.0 ) ) {

				let nodeConst19 = max( ( - nodeVar65.z ), 0.0 );
				nodeVar67 = ( - nodeConst19 );

			} else {

				let nodeConst19 = max( ( - nodeVar65.z ), 0.0 );
				nodeVar67 = nodeConst19;

			}

			nodeVar65.y = ( nodeVar65.y + nodeVar67 );
			let nodeConst20 = floor( ( nodeVar59.y / 256.0 ) );
			let nodeConst21 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst22 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar57 ) + vec2<f32>( 0.5 ) ) * nodeConst21 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst21 );
			let nodeConst23 = ( object.nodeUniform14 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst22.x, ( 1.0 - nodeConst22.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst24 = ( nodeConst23.xyz / vec3<f32>( nodeConst23.w ) );

			if ( ( ( ( nodeConst20 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar62 ), ( ( nodeConst24 * vec3<f32>( ( nodeVar59.x / nodeConst24.z ) ) ) - nodeVar38 ) ) ) < nodeVar49 ) ) && ( dot( normalize( nodeVar65 ), nodeVar39 ) > 0.9 ) ) ) {

				nodeVar68 = ( ( 1.0 - nodeVar48.x ) * ( 1.0 - nodeVar48.y ) );
				nodeVar69 = textureLoad( nodeUniform15, nodeVar57, u32( 0u ) );
				nodeVar70 = nodeVar69;
				nodeVar71 = textureLoad( nodeUniform16, nodeVar57, u32( 0u ) );
				nodeVar50 = ( nodeVar50 + ( nodeVar71 * vec4<f32>( nodeVar68 ) ) );
				nodeVar51 = ( nodeVar51 + ( nodeVar70 * vec4<f32>( nodeVar68 ) ) );
				nodeVar52 = ( nodeVar52 + ( ( nodeVar59.y - ( nodeConst20 * 256.0 ) ) * nodeVar68 ) );
				nodeVar53 = ( nodeVar53 + ( nodeVar61.w * nodeVar68 ) );
				nodeVar54 = ( nodeVar54 + nodeVar68 );
				nodeVar55 = min( nodeVar55, nodeVar70.xyz );
				nodeVar56 = max( nodeVar56, nodeVar70.xyz );
				

			}

			

		}

		nodeVar72 = ( nodeVar47 + vec2<i32>( 1, 0 ) );

		if ( ( ( ( ( nodeVar72.x >= 0 ) && ( nodeVar72.y >= 0 ) ) && ( nodeVar72.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar72.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar73 = textureLoad( nodeUniform12, nodeVar72, u32( 0u ) ).xy;
			nodeVar74 = nodeVar73;
			nodeVar75 = textureLoad( nodeUniform13, nodeVar72, u32( 0u ) );
			nodeVar76 = nodeVar75;
			nodeVar77 = vec3<f32>( nodeVar76.xy, ( ( 1.0 - abs( nodeVar76.xy.x ) ) - abs( nodeVar76.xy.y ) ) );

			if ( ( nodeVar77.x >= 0.0 ) ) {

				let nodeConst25 = max( ( - nodeVar77.z ), 0.0 );
				nodeVar78 = ( - nodeConst25 );

			} else {

				let nodeConst25 = max( ( - nodeVar77.z ), 0.0 );
				nodeVar78 = nodeConst25;

			}

			nodeVar77.x = ( nodeVar77.x + nodeVar78 );

			if ( ( nodeVar77.y >= 0.0 ) ) {

				let nodeConst25 = max( ( - nodeVar77.z ), 0.0 );
				nodeVar79 = ( - nodeConst25 );

			} else {

				let nodeConst25 = max( ( - nodeVar77.z ), 0.0 );
				nodeVar79 = nodeConst25;

			}

			nodeVar77.y = ( nodeVar77.y + nodeVar79 );
			nodeVar80 = vec3<f32>( nodeVar76.xy, ( ( 1.0 - abs( nodeVar76.xy.x ) ) - abs( nodeVar76.xy.y ) ) );

			if ( ( nodeVar80.x >= 0.0 ) ) {

				let nodeConst26 = max( ( - nodeVar80.z ), 0.0 );
				nodeVar81 = ( - nodeConst26 );

			} else {

				let nodeConst26 = max( ( - nodeVar80.z ), 0.0 );
				nodeVar81 = nodeConst26;

			}

			nodeVar80.x = ( nodeVar80.x + nodeVar81 );

			if ( ( nodeVar80.y >= 0.0 ) ) {

				let nodeConst26 = max( ( - nodeVar80.z ), 0.0 );
				nodeVar82 = ( - nodeConst26 );

			} else {

				let nodeConst26 = max( ( - nodeVar80.z ), 0.0 );
				nodeVar82 = nodeConst26;

			}

			nodeVar80.y = ( nodeVar80.y + nodeVar82 );
			let nodeConst27 = floor( ( nodeVar74.y / 256.0 ) );
			let nodeConst28 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst29 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar72 ) + vec2<f32>( 0.5 ) ) * nodeConst28 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst28 );
			let nodeConst30 = ( object.nodeUniform14 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst29.x, ( 1.0 - nodeConst29.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst31 = ( nodeConst30.xyz / vec3<f32>( nodeConst30.w ) );

			if ( ( ( ( nodeConst27 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar77 ), ( ( nodeConst31 * vec3<f32>( ( nodeVar74.x / nodeConst31.z ) ) ) - nodeVar38 ) ) ) < nodeVar49 ) ) && ( dot( normalize( nodeVar80 ), nodeVar39 ) > 0.9 ) ) ) {

				nodeVar83 = ( nodeVar48.x * ( 1.0 - nodeVar48.y ) );
				nodeVar84 = textureLoad( nodeUniform15, nodeVar72, u32( 0u ) );
				nodeVar85 = nodeVar84;
				nodeVar86 = textureLoad( nodeUniform16, nodeVar72, u32( 0u ) );
				nodeVar50 = ( nodeVar50 + ( nodeVar86 * vec4<f32>( nodeVar83 ) ) );
				nodeVar51 = ( nodeVar51 + ( nodeVar85 * vec4<f32>( nodeVar83 ) ) );
				nodeVar52 = ( nodeVar52 + ( ( nodeVar74.y - ( nodeConst27 * 256.0 ) ) * nodeVar83 ) );
				nodeVar53 = ( nodeVar53 + ( nodeVar76.w * nodeVar83 ) );
				nodeVar54 = ( nodeVar54 + nodeVar83 );
				nodeVar55 = min( nodeVar55, nodeVar85.xyz );
				nodeVar56 = max( nodeVar56, nodeVar85.xyz );
				

			}

			

		}

		nodeVar87 = ( nodeVar47 + vec2<i32>( 0, 1 ) );

		if ( ( ( ( ( nodeVar87.x >= 0 ) && ( nodeVar87.y >= 0 ) ) && ( nodeVar87.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar87.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar88 = textureLoad( nodeUniform12, nodeVar87, u32( 0u ) ).xy;
			nodeVar89 = nodeVar88;
			nodeVar90 = textureLoad( nodeUniform13, nodeVar87, u32( 0u ) );
			nodeVar91 = nodeVar90;
			nodeVar92 = vec3<f32>( nodeVar91.xy, ( ( 1.0 - abs( nodeVar91.xy.x ) ) - abs( nodeVar91.xy.y ) ) );

			if ( ( nodeVar92.x >= 0.0 ) ) {

				let nodeConst32 = max( ( - nodeVar92.z ), 0.0 );
				nodeVar93 = ( - nodeConst32 );

			} else {

				let nodeConst32 = max( ( - nodeVar92.z ), 0.0 );
				nodeVar93 = nodeConst32;

			}

			nodeVar92.x = ( nodeVar92.x + nodeVar93 );

			if ( ( nodeVar92.y >= 0.0 ) ) {

				let nodeConst32 = max( ( - nodeVar92.z ), 0.0 );
				nodeVar94 = ( - nodeConst32 );

			} else {

				let nodeConst32 = max( ( - nodeVar92.z ), 0.0 );
				nodeVar94 = nodeConst32;

			}

			nodeVar92.y = ( nodeVar92.y + nodeVar94 );
			nodeVar95 = vec3<f32>( nodeVar91.xy, ( ( 1.0 - abs( nodeVar91.xy.x ) ) - abs( nodeVar91.xy.y ) ) );

			if ( ( nodeVar95.x >= 0.0 ) ) {

				let nodeConst33 = max( ( - nodeVar95.z ), 0.0 );
				nodeVar96 = ( - nodeConst33 );

			} else {

				let nodeConst33 = max( ( - nodeVar95.z ), 0.0 );
				nodeVar96 = nodeConst33;

			}

			nodeVar95.x = ( nodeVar95.x + nodeVar96 );

			if ( ( nodeVar95.y >= 0.0 ) ) {

				let nodeConst33 = max( ( - nodeVar95.z ), 0.0 );
				nodeVar97 = ( - nodeConst33 );

			} else {

				let nodeConst33 = max( ( - nodeVar95.z ), 0.0 );
				nodeVar97 = nodeConst33;

			}

			nodeVar95.y = ( nodeVar95.y + nodeVar97 );
			let nodeConst34 = floor( ( nodeVar89.y / 256.0 ) );
			let nodeConst35 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst36 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar87 ) + vec2<f32>( 0.5 ) ) * nodeConst35 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst35 );
			let nodeConst37 = ( object.nodeUniform14 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst36.x, ( 1.0 - nodeConst36.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst38 = ( nodeConst37.xyz / vec3<f32>( nodeConst37.w ) );

			if ( ( ( ( nodeConst34 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar92 ), ( ( nodeConst38 * vec3<f32>( ( nodeVar89.x / nodeConst38.z ) ) ) - nodeVar38 ) ) ) < nodeVar49 ) ) && ( dot( normalize( nodeVar95 ), nodeVar39 ) > 0.9 ) ) ) {

				nodeVar98 = ( ( 1.0 - nodeVar48.x ) * nodeVar48.y );
				nodeVar99 = textureLoad( nodeUniform15, nodeVar87, u32( 0u ) );
				nodeVar100 = nodeVar99;
				nodeVar101 = textureLoad( nodeUniform16, nodeVar87, u32( 0u ) );
				nodeVar50 = ( nodeVar50 + ( nodeVar101 * vec4<f32>( nodeVar98 ) ) );
				nodeVar51 = ( nodeVar51 + ( nodeVar100 * vec4<f32>( nodeVar98 ) ) );
				nodeVar52 = ( nodeVar52 + ( ( nodeVar89.y - ( nodeConst34 * 256.0 ) ) * nodeVar98 ) );
				nodeVar53 = ( nodeVar53 + ( nodeVar91.w * nodeVar98 ) );
				nodeVar54 = ( nodeVar54 + nodeVar98 );
				nodeVar55 = min( nodeVar55, nodeVar100.xyz );
				nodeVar56 = max( nodeVar56, nodeVar100.xyz );
				

			}

			

		}

		nodeVar102 = ( nodeVar47 + vec2<i32>( 1, 1 ) );

		if ( ( ( ( ( nodeVar102.x >= 0 ) && ( nodeVar102.y >= 0 ) ) && ( nodeVar102.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar102.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar103 = textureLoad( nodeUniform12, nodeVar102, u32( 0u ) ).xy;
			nodeVar104 = nodeVar103;
			nodeVar105 = textureLoad( nodeUniform13, nodeVar102, u32( 0u ) );
			nodeVar106 = nodeVar105;
			nodeVar107 = vec3<f32>( nodeVar106.xy, ( ( 1.0 - abs( nodeVar106.xy.x ) ) - abs( nodeVar106.xy.y ) ) );

			if ( ( nodeVar107.x >= 0.0 ) ) {

				let nodeConst39 = max( ( - nodeVar107.z ), 0.0 );
				nodeVar108 = ( - nodeConst39 );

			} else {

				let nodeConst39 = max( ( - nodeVar107.z ), 0.0 );
				nodeVar108 = nodeConst39;

			}

			nodeVar107.x = ( nodeVar107.x + nodeVar108 );

			if ( ( nodeVar107.y >= 0.0 ) ) {

				let nodeConst39 = max( ( - nodeVar107.z ), 0.0 );
				nodeVar109 = ( - nodeConst39 );

			} else {

				let nodeConst39 = max( ( - nodeVar107.z ), 0.0 );
				nodeVar109 = nodeConst39;

			}

			nodeVar107.y = ( nodeVar107.y + nodeVar109 );
			nodeVar110 = vec3<f32>( nodeVar106.xy, ( ( 1.0 - abs( nodeVar106.xy.x ) ) - abs( nodeVar106.xy.y ) ) );

			if ( ( nodeVar110.x >= 0.0 ) ) {

				let nodeConst40 = max( ( - nodeVar110.z ), 0.0 );
				nodeVar111 = ( - nodeConst40 );

			} else {

				let nodeConst40 = max( ( - nodeVar110.z ), 0.0 );
				nodeVar111 = nodeConst40;

			}

			nodeVar110.x = ( nodeVar110.x + nodeVar111 );

			if ( ( nodeVar110.y >= 0.0 ) ) {

				let nodeConst40 = max( ( - nodeVar110.z ), 0.0 );
				nodeVar112 = ( - nodeConst40 );

			} else {

				let nodeConst40 = max( ( - nodeVar110.z ), 0.0 );
				nodeVar112 = nodeConst40;

			}

			nodeVar110.y = ( nodeVar110.y + nodeVar112 );
			let nodeConst41 = floor( ( nodeVar104.y / 256.0 ) );
			let nodeConst42 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst43 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar102 ) + vec2<f32>( 0.5 ) ) * nodeConst42 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst42 );
			let nodeConst44 = ( object.nodeUniform14 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst43.x, ( 1.0 - nodeConst43.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst45 = ( nodeConst44.xyz / vec3<f32>( nodeConst44.w ) );

			if ( ( ( ( nodeConst41 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar107 ), ( ( nodeConst45 * vec3<f32>( ( nodeVar104.x / nodeConst45.z ) ) ) - nodeVar38 ) ) ) < nodeVar49 ) ) && ( dot( normalize( nodeVar110 ), nodeVar39 ) > 0.9 ) ) ) {

				nodeVar113 = ( nodeVar48.x * nodeVar48.y );
				nodeVar114 = textureLoad( nodeUniform15, nodeVar102, u32( 0u ) );
				nodeVar115 = nodeVar114;
				nodeVar116 = textureLoad( nodeUniform16, nodeVar102, u32( 0u ) );
				nodeVar50 = ( nodeVar50 + ( nodeVar116 * vec4<f32>( nodeVar113 ) ) );
				nodeVar51 = ( nodeVar51 + ( nodeVar115 * vec4<f32>( nodeVar113 ) ) );
				nodeVar52 = ( nodeVar52 + ( ( nodeVar104.y - ( nodeConst41 * 256.0 ) ) * nodeVar113 ) );
				nodeVar53 = ( nodeVar53 + ( nodeVar106.w * nodeVar113 ) );
				nodeVar54 = ( nodeVar54 + nodeVar113 );
				nodeVar55 = min( nodeVar55, nodeVar115.xyz );
				nodeVar56 = max( nodeVar56, nodeVar115.xyz );
				

			}

			

		}


		if ( ( nodeVar54 > 0.01 ) ) {

			nodeVar117 = ( nodeVar50 / vec4<f32>( nodeVar54 ) );
			nodeVar118 = ( nodeVar51 / vec4<f32>( nodeVar54 ) );
			nodeVar119 = min( ( ( nodeVar52 / nodeVar54 ) + 1.0 ), object.nodeUniform17 );
			let nodeConst46 = ( nodeVar20.xyz - nodeVar19.xyz );
			let nodeConst47 = min( nodeVar119, 4.0 );
			nodeVar11 = mix( nodeVar9.xyz, clamp( nodeVar118.xyz, ( nodeVar19.xyz - nodeConst46 ), ( nodeVar20.xyz + nodeConst46 ) ), ( ( nodeConst47 - 1.0 ) / nodeConst47 ) );
			let nodeConst48 = ( abs( ( nodeVar117.xyz - nodeVar11 ) ) / ( max( max( ( nodeVar56 - nodeVar55 ), nodeConst46 ), ( nodeVar11 * vec3<f32>( 0.05 ) ) ) + vec3<f32>( 0.001 ) ) );
			nodeVar120 = smoothstep( 1.0, 2.0, max( max( nodeConst48.x, nodeConst48.y ), nodeConst48.z ) );
			nodeVar119 = mix( nodeVar119, 1.0, nodeVar120 );
			nodeVar11 = mix( nodeVar11, nodeVar9.xyz, nodeVar120 );
			nodeVar121 = ( 1.0 / nodeVar119 );
			nodeVar10 = mix( vec4<f32>( clamp( nodeVar117.xyz, min( min( nodeVar55, nodeVar11 ), nodeVar9.xyz ), max( max( nodeVar56, nodeVar11 ), nodeVar9.xyz ) ), 1.0 ), nodeVar9, nodeVar121 );
			let nodeConst49 = ( dot( nodeVar9.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - dot( nodeVar117.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) );
			nodeVar12 = ( ( 1.0 - nodeVar121 ) * ( nodeVar118.w + ( ( nodeVar121 * nodeConst49 ) * nodeConst49 ) ) );
			nodeVar13 = nodeVar119;
			nodeVar14 = mix( ( nodeVar53 / nodeVar54 ), nodeConst8, nodeVar121 );
			

		}

		

	}


	if ( ( nodeVar4.w > 0.0 ) ) {

		let nodeConst50 = mix( max( ( nodeVar18 - ( nodeVar17 * nodeVar17 ) ), 0.0 ), nodeVar12, clamp( ( ( nodeVar13 - 1.0 ) / 3.0 ), 0.0, 1.0 ) );
		nodeVar122 = sqrt( nodeConst50 );

	} else {

		nodeVar122 = -1.0;

	}

	nodeVar10.w = nodeVar122;
	let nodeConst50 = mix( max( ( nodeVar18 - ( nodeVar17 * nodeVar17 ) ), 0.0 ), nodeVar12, clamp( ( ( nodeVar13 - 1.0 ) / 3.0 ), 0.0, 1.0 ) );

	if ( ( nodeConst5.w > 0.0 ) ) {

		nodeVar124 = nodeConst5.z;

	} else {

		nodeVar124 = 0.0;

	}


	if ( ( nodeVar4.w > 0.0 ) ) {

		nodeVar125 = nodeVar13;

	} else {

		nodeVar125 = 0.0;

	}


	if ( ( nodeConst6.xyz.z < 0.0 ) ) {

		let nodeConst51 = ( nodeConst6.xyz.xy / vec2<f32>( ( ( abs( nodeConst6.xyz.x ) + abs( nodeConst6.xyz.y ) ) + abs( nodeConst6.xyz.z ) ) ) );

		if ( ( nodeConst51.x >= 0.0 ) ) {

			nodeVar127 = 1.0;

		} else {

			nodeVar127 = -1.0;

		}


		if ( ( nodeConst51.y >= 0.0 ) ) {

			nodeVar128 = 1.0;

		} else {

			nodeVar128 = -1.0;

		}

		nodeVar126 = ( ( vec2<f32>( 1.0 ) - abs( nodeConst51.yx ) ) * vec2<f32>( nodeVar127, nodeVar128 ) );

	} else {

		let nodeConst51 = ( nodeConst6.xyz.xy / vec2<f32>( ( ( abs( nodeConst6.xyz.x ) + abs( nodeConst6.xyz.y ) ) + abs( nodeConst6.xyz.z ) ) ) );
		nodeVar126 = nodeConst51;

	}

	nodeVar123 = StructType0( nodeVar10, vec4<f32>( nodeVar11, nodeConst50 ), vec4<f32>( nodeVar124, ( ( nodeConst5.w * 256.0 ) + nodeVar125 ), 0.0, 0.0 ), vec4<f32>( nodeVar126, nodeConst6.w, nodeVar14 ) );
	output.m0 = nodeVar123.m0;
	output.m1 = nodeVar123.m1;
	output.m2 = nodeVar123.m2;
	output.m3 = nodeVar123.m3;

	// result

	return output;

}
