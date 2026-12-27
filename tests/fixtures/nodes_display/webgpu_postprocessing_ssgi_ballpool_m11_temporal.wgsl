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
@binding( 6 ) @group( 0 ) var nodeUniform8_sampler : sampler;
@binding( 7 ) @group( 0 ) var nodeUniform8 : texture_2d<f32>;
@binding( 8 ) @group( 0 ) var nodeUniform10_sampler : sampler;
@binding( 9 ) @group( 0 ) var nodeUniform10 : texture_2d<f32>;
@binding( 10 ) @group( 0 ) var nodeUniform11_sampler : sampler;
@binding( 11 ) @group( 0 ) var nodeUniform11 : texture_2d<f32>;
@binding( 12 ) @group( 0 ) var nodeUniform13_sampler : sampler;
@binding( 13 ) @group( 0 ) var nodeUniform13 : texture_2d<f32>;
@binding( 14 ) @group( 0 ) var nodeUniform14_sampler : sampler;
@binding( 15 ) @group( 0 ) var nodeUniform14 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec2<f32>,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform5 : u32,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : mat4x4<f32>,
	nodeUniform9 : vec2<f32>,
	nodeUniform12 : mat4x4<f32>,
	nodeUniform15 : f32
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
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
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
var<private> nodeVar34 : bool;
var<private> nodeVar35 : vec3<f32>;
var<private> nodeVar36 : vec3<f32>;
var<private> nodeVar37 : vec4<f32>;
var<private> nodeVar38 : vec2<f32>;
var<private> nodeVar39 : vec2<f32>;
var<private> nodeVar40 : vec2<i32>;
var<private> nodeVar41 : vec2<f32>;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : vec3<f32>;
var<private> nodeVar48 : vec3<f32>;
var<private> nodeVar49 : vec2<i32>;
var<private> nodeVar50 : vec2<f32>;
var<private> nodeVar51 : vec2<f32>;
var<private> nodeVar52 : vec2<f32>;
var<private> nodeVar53 : vec2<f32>;
var<private> nodeVar54 : vec3<f32>;
var<private> nodeVar55 : f32;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : vec3<f32>;
var<private> nodeVar58 : f32;
var<private> nodeVar59 : f32;
var<private> nodeVar60 : f32;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec4<f32>;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : vec2<i32>;
var<private> nodeVar65 : vec2<f32>;
var<private> nodeVar66 : vec2<f32>;
var<private> nodeVar67 : vec2<f32>;
var<private> nodeVar68 : vec2<f32>;
var<private> nodeVar69 : vec3<f32>;
var<private> nodeVar70 : f32;
var<private> nodeVar71 : f32;
var<private> nodeVar72 : vec3<f32>;
var<private> nodeVar73 : f32;
var<private> nodeVar74 : f32;
var<private> nodeVar75 : f32;
var<private> nodeVar76 : vec4<f32>;
var<private> nodeVar77 : vec4<f32>;
var<private> nodeVar78 : vec4<f32>;
var<private> nodeVar79 : vec2<i32>;
var<private> nodeVar80 : vec2<f32>;
var<private> nodeVar81 : vec2<f32>;
var<private> nodeVar82 : vec2<f32>;
var<private> nodeVar83 : vec2<f32>;
var<private> nodeVar84 : vec3<f32>;
var<private> nodeVar85 : f32;
var<private> nodeVar86 : f32;
var<private> nodeVar87 : vec3<f32>;
var<private> nodeVar88 : f32;
var<private> nodeVar89 : f32;
var<private> nodeVar90 : f32;
var<private> nodeVar91 : vec4<f32>;
var<private> nodeVar92 : vec4<f32>;
var<private> nodeVar93 : vec4<f32>;
var<private> nodeVar94 : vec2<i32>;
var<private> nodeVar95 : vec2<f32>;
var<private> nodeVar96 : vec2<f32>;
var<private> nodeVar97 : vec2<f32>;
var<private> nodeVar98 : vec2<f32>;
var<private> nodeVar99 : vec3<f32>;
var<private> nodeVar100 : f32;
var<private> nodeVar101 : f32;
var<private> nodeVar102 : vec3<f32>;
var<private> nodeVar103 : f32;
var<private> nodeVar104 : f32;
var<private> nodeVar105 : f32;
var<private> nodeVar106 : vec4<f32>;
var<private> nodeVar107 : vec4<f32>;
var<private> nodeVar108 : vec4<f32>;
var<private> nodeVar109 : vec4<f32>;
var<private> nodeVar110 : vec4<f32>;
var<private> nodeVar111 : f32;
var<private> nodeVar112 : f32;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : StructType0;
var<private> nodeVar115 : f32;
var<private> nodeVar116 : f32;
var<private> nodeVar117 : vec2<f32>;
var<private> nodeVar118 : f32;
var<private> nodeVar119 : f32;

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
	let nodeConst6 = vec4<f32>( ( ( nodeVar5 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) ).xyz, 1.0 );
	nodeVar6 = nodeConst6;
	nodeVar7 = textureLoad( nodeUniform4, nodeConst0, u32( 0u ) );
	nodeVar8 = vec4<f32>( nodeVar7.xyz, nodeVar7.w );
	nodeVar9 = nodeVar8;
	nodeVar10 = nodeVar8.xyz;
	nodeVar11 = 0.0;
	nodeVar12 = 1.0;
	nodeVar13 = 1.0;
	nodeVar14 = 0.0;
	nodeVar15 = 0.0;
	nodeVar16 = nodeVar8;
	nodeVar17 = nodeVar8;
	nodeVar18 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar19 = vec4<f32>( nodeVar18.xyz, nodeVar18.w );
	let nodeConst7 = dot( nodeVar19.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar14 = ( nodeVar14 + nodeConst7 );
	nodeVar15 = ( nodeVar15 + ( nodeConst7 * nodeConst7 ) );
	nodeVar16 = min( nodeVar16, nodeVar19 );
	nodeVar17 = max( nodeVar17, nodeVar19 );
	nodeVar20 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( -1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar21 = vec4<f32>( nodeVar20.xyz, nodeVar20.w );
	let nodeConst8 = dot( nodeVar21.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar14 = ( nodeVar14 + nodeConst8 );
	nodeVar15 = ( nodeVar15 + ( nodeConst8 * nodeConst8 ) );
	nodeVar16 = min( nodeVar16, nodeVar21 );
	nodeVar17 = max( nodeVar17, nodeVar21 );
	nodeVar22 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 0, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar23 = vec4<f32>( nodeVar22.xyz, nodeVar22.w );
	let nodeConst9 = dot( nodeVar23.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar14 = ( nodeVar14 + nodeConst9 );
	nodeVar15 = ( nodeVar15 + ( nodeConst9 * nodeConst9 ) );
	nodeVar16 = min( nodeVar16, nodeVar23 );
	nodeVar17 = max( nodeVar17, nodeVar23 );
	nodeVar24 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 0, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar25 = vec4<f32>( nodeVar24.xyz, nodeVar24.w );
	let nodeConst10 = dot( nodeVar25.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar14 = ( nodeVar14 + nodeConst10 );
	nodeVar15 = ( nodeVar15 + ( nodeConst10 * nodeConst10 ) );
	nodeVar16 = min( nodeVar16, nodeVar25 );
	nodeVar17 = max( nodeVar17, nodeVar25 );
	nodeVar26 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar27 = vec4<f32>( nodeVar26.xyz, nodeVar26.w );
	let nodeConst11 = dot( nodeVar27.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar14 = ( nodeVar14 + nodeConst11 );
	nodeVar15 = ( nodeVar15 + ( nodeConst11 * nodeConst11 ) );
	nodeVar16 = min( nodeVar16, nodeVar27 );
	nodeVar17 = max( nodeVar17, nodeVar27 );
	nodeVar28 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( -1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar29 = vec4<f32>( nodeVar28.xyz, nodeVar28.w );
	let nodeConst12 = dot( nodeVar29.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar14 = ( nodeVar14 + nodeConst12 );
	nodeVar15 = ( nodeVar15 + ( nodeConst12 * nodeConst12 ) );
	nodeVar16 = min( nodeVar16, nodeVar29 );
	nodeVar17 = max( nodeVar17, nodeVar29 );
	nodeVar30 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar31 = vec4<f32>( nodeVar30.xyz, nodeVar30.w );
	let nodeConst13 = dot( nodeVar31.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar14 = ( nodeVar14 + nodeConst13 );
	nodeVar15 = ( nodeVar15 + ( nodeConst13 * nodeConst13 ) );
	nodeVar16 = min( nodeVar16, nodeVar31 );
	nodeVar17 = max( nodeVar17, nodeVar31 );
	nodeVar32 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( -1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	nodeVar33 = vec4<f32>( nodeVar32.xyz, nodeVar32.w );
	let nodeConst14 = dot( nodeVar33.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar14 = ( nodeVar14 + nodeConst14 );
	nodeVar15 = ( nodeVar15 + ( nodeConst14 * nodeConst14 ) );
	nodeVar16 = min( nodeVar16, nodeVar33 );
	nodeVar17 = max( nodeVar17, nodeVar33 );
	let nodeConst15 = dot( nodeVar8.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar14 = ( nodeVar14 + nodeConst15 );
	nodeVar15 = ( nodeVar15 + ( nodeConst15 * nodeConst15 ) );
	nodeVar16 = min( nodeVar16, nodeVar8 );
	nodeVar17 = max( nodeVar17, nodeVar8 );
	nodeVar14 = ( nodeVar14 / 9.0 );
	nodeVar15 = ( nodeVar15 / 9.0 );
	nodeVar34 = bool( object.nodeUniform5 );

	if ( ( ( nodeVar4.w > 0.0 ) && nodeVar34 ) ) {

		nodeVar35 = ( object.nodeUniform6 * ( object.nodeUniform7 * vec4<f32>( nodeVar4.xyz, 1.0 ) ) ).xyz;
		nodeVar36 = normalize( ( object.nodeUniform6 * ( object.nodeUniform7 * vec4<f32>( nodeVar6.xyz, 0.0 ) ) ).xyz );
		nodeVar37 = textureSample( nodeUniform8, nodeUniform8_sampler, nodeConst3 );
		nodeVar38 = ( ( nodeVar0 - ( nodeVar37.xy * vec2<f32>( 0.5, -0.5 ) ) ) + object.nodeUniform9 );
		nodeVar39 = ( ( nodeVar38 * object.nodeUniform0 ) - vec2<f32>( 0.5 ) );
		nodeVar40 = vec2<i32>( floor( nodeVar39 ) );
		nodeVar41 = ( nodeVar39 - floor( nodeVar39 ) );
		nodeVar42 = ( abs( nodeVar35.z ) * 0.02 );
		nodeVar43 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar44 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar45 = 0.0;
		nodeVar46 = 0.0;
		nodeVar47 = vec3<f32>( 1000000000.0, 1000000000.0, 1000000000.0 );
		nodeVar48 = vec3<f32>( -1000000000.0, -1000000000.0, -1000000000.0 );
		nodeVar49 = ( nodeVar40 + vec2<i32>( 0, 0 ) );

		if ( ( ( ( ( nodeVar49.x >= 0 ) && ( nodeVar49.y >= 0 ) ) && ( nodeVar49.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar49.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar50 = textureLoad( nodeUniform10, nodeVar49, u32( 0u ) ).xy;
			nodeVar51 = nodeVar50;
			nodeVar52 = textureLoad( nodeUniform11, nodeVar49, u32( 0u ) ).xy;
			nodeVar53 = nodeVar52;
			nodeVar54 = vec3<f32>( nodeVar53, ( ( 1.0 - abs( nodeVar53.x ) ) - abs( nodeVar53.y ) ) );

			if ( ( nodeVar54.x >= 0.0 ) ) {

				let nodeConst16 = max( ( - nodeVar54.z ), 0.0 );
				nodeVar55 = ( - nodeConst16 );

			} else {

				let nodeConst16 = max( ( - nodeVar54.z ), 0.0 );
				nodeVar55 = nodeConst16;

			}

			nodeVar54.x = ( nodeVar54.x + nodeVar55 );

			if ( ( nodeVar54.y >= 0.0 ) ) {

				let nodeConst16 = max( ( - nodeVar54.z ), 0.0 );
				nodeVar56 = ( - nodeConst16 );

			} else {

				let nodeConst16 = max( ( - nodeVar54.z ), 0.0 );
				nodeVar56 = nodeConst16;

			}

			nodeVar54.y = ( nodeVar54.y + nodeVar56 );
			nodeVar57 = vec3<f32>( nodeVar53, ( ( 1.0 - abs( nodeVar53.x ) ) - abs( nodeVar53.y ) ) );

			if ( ( nodeVar57.x >= 0.0 ) ) {

				let nodeConst17 = max( ( - nodeVar57.z ), 0.0 );
				nodeVar58 = ( - nodeConst17 );

			} else {

				let nodeConst17 = max( ( - nodeVar57.z ), 0.0 );
				nodeVar58 = nodeConst17;

			}

			nodeVar57.x = ( nodeVar57.x + nodeVar58 );

			if ( ( nodeVar57.y >= 0.0 ) ) {

				let nodeConst17 = max( ( - nodeVar57.z ), 0.0 );
				nodeVar59 = ( - nodeConst17 );

			} else {

				let nodeConst17 = max( ( - nodeVar57.z ), 0.0 );
				nodeVar59 = nodeConst17;

			}

			nodeVar57.y = ( nodeVar57.y + nodeVar59 );
			let nodeConst18 = floor( ( nodeVar51.y / 256.0 ) );
			let nodeConst19 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst20 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar49 ) + vec2<f32>( 0.5 ) ) * nodeConst19 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst19 );
			let nodeConst21 = ( object.nodeUniform12 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst20.x, ( 1.0 - nodeConst20.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst22 = ( nodeConst21.xyz / vec3<f32>( nodeConst21.w ) );

			if ( ( ( ( nodeConst18 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar54 ), ( ( nodeConst22 * vec3<f32>( ( nodeVar51.x / nodeConst22.z ) ) ) - nodeVar35 ) ) ) < nodeVar42 ) ) && ( dot( normalize( nodeVar57 ), nodeVar36 ) > 0.9 ) ) ) {

				nodeVar60 = ( ( 1.0 - nodeVar41.x ) * ( 1.0 - nodeVar41.y ) );
				nodeVar61 = textureLoad( nodeUniform13, nodeVar49, u32( 0u ) );
				nodeVar62 = nodeVar61;
				nodeVar63 = textureLoad( nodeUniform14, nodeVar49, u32( 0u ) );
				nodeVar43 = ( nodeVar43 + ( nodeVar63 * vec4<f32>( nodeVar60 ) ) );
				nodeVar44 = ( nodeVar44 + ( nodeVar62 * vec4<f32>( nodeVar60 ) ) );
				nodeVar45 = ( nodeVar45 + ( ( nodeVar51.y - ( nodeConst18 * 256.0 ) ) * nodeVar60 ) );
				nodeVar46 = ( nodeVar46 + nodeVar60 );
				nodeVar47 = min( nodeVar47, nodeVar62.xyz );
				nodeVar48 = max( nodeVar48, nodeVar62.xyz );
				

			}

			

		}

		nodeVar64 = ( nodeVar40 + vec2<i32>( 1, 0 ) );

		if ( ( ( ( ( nodeVar64.x >= 0 ) && ( nodeVar64.y >= 0 ) ) && ( nodeVar64.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar64.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar65 = textureLoad( nodeUniform10, nodeVar64, u32( 0u ) ).xy;
			nodeVar66 = nodeVar65;
			nodeVar67 = textureLoad( nodeUniform11, nodeVar64, u32( 0u ) ).xy;
			nodeVar68 = nodeVar67;
			nodeVar69 = vec3<f32>( nodeVar68, ( ( 1.0 - abs( nodeVar68.x ) ) - abs( nodeVar68.y ) ) );

			if ( ( nodeVar69.x >= 0.0 ) ) {

				let nodeConst23 = max( ( - nodeVar69.z ), 0.0 );
				nodeVar70 = ( - nodeConst23 );

			} else {

				let nodeConst23 = max( ( - nodeVar69.z ), 0.0 );
				nodeVar70 = nodeConst23;

			}

			nodeVar69.x = ( nodeVar69.x + nodeVar70 );

			if ( ( nodeVar69.y >= 0.0 ) ) {

				let nodeConst23 = max( ( - nodeVar69.z ), 0.0 );
				nodeVar71 = ( - nodeConst23 );

			} else {

				let nodeConst23 = max( ( - nodeVar69.z ), 0.0 );
				nodeVar71 = nodeConst23;

			}

			nodeVar69.y = ( nodeVar69.y + nodeVar71 );
			nodeVar72 = vec3<f32>( nodeVar68, ( ( 1.0 - abs( nodeVar68.x ) ) - abs( nodeVar68.y ) ) );

			if ( ( nodeVar72.x >= 0.0 ) ) {

				let nodeConst24 = max( ( - nodeVar72.z ), 0.0 );
				nodeVar73 = ( - nodeConst24 );

			} else {

				let nodeConst24 = max( ( - nodeVar72.z ), 0.0 );
				nodeVar73 = nodeConst24;

			}

			nodeVar72.x = ( nodeVar72.x + nodeVar73 );

			if ( ( nodeVar72.y >= 0.0 ) ) {

				let nodeConst24 = max( ( - nodeVar72.z ), 0.0 );
				nodeVar74 = ( - nodeConst24 );

			} else {

				let nodeConst24 = max( ( - nodeVar72.z ), 0.0 );
				nodeVar74 = nodeConst24;

			}

			nodeVar72.y = ( nodeVar72.y + nodeVar74 );
			let nodeConst25 = floor( ( nodeVar66.y / 256.0 ) );
			let nodeConst26 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst27 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar64 ) + vec2<f32>( 0.5 ) ) * nodeConst26 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst26 );
			let nodeConst28 = ( object.nodeUniform12 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst27.x, ( 1.0 - nodeConst27.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst29 = ( nodeConst28.xyz / vec3<f32>( nodeConst28.w ) );

			if ( ( ( ( nodeConst25 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar69 ), ( ( nodeConst29 * vec3<f32>( ( nodeVar66.x / nodeConst29.z ) ) ) - nodeVar35 ) ) ) < nodeVar42 ) ) && ( dot( normalize( nodeVar72 ), nodeVar36 ) > 0.9 ) ) ) {

				nodeVar75 = ( nodeVar41.x * ( 1.0 - nodeVar41.y ) );
				nodeVar76 = textureLoad( nodeUniform13, nodeVar64, u32( 0u ) );
				nodeVar77 = nodeVar76;
				nodeVar78 = textureLoad( nodeUniform14, nodeVar64, u32( 0u ) );
				nodeVar43 = ( nodeVar43 + ( nodeVar78 * vec4<f32>( nodeVar75 ) ) );
				nodeVar44 = ( nodeVar44 + ( nodeVar77 * vec4<f32>( nodeVar75 ) ) );
				nodeVar45 = ( nodeVar45 + ( ( nodeVar66.y - ( nodeConst25 * 256.0 ) ) * nodeVar75 ) );
				nodeVar46 = ( nodeVar46 + nodeVar75 );
				nodeVar47 = min( nodeVar47, nodeVar77.xyz );
				nodeVar48 = max( nodeVar48, nodeVar77.xyz );
				

			}

			

		}

		nodeVar79 = ( nodeVar40 + vec2<i32>( 0, 1 ) );

		if ( ( ( ( ( nodeVar79.x >= 0 ) && ( nodeVar79.y >= 0 ) ) && ( nodeVar79.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar79.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar80 = textureLoad( nodeUniform10, nodeVar79, u32( 0u ) ).xy;
			nodeVar81 = nodeVar80;
			nodeVar82 = textureLoad( nodeUniform11, nodeVar79, u32( 0u ) ).xy;
			nodeVar83 = nodeVar82;
			nodeVar84 = vec3<f32>( nodeVar83, ( ( 1.0 - abs( nodeVar83.x ) ) - abs( nodeVar83.y ) ) );

			if ( ( nodeVar84.x >= 0.0 ) ) {

				let nodeConst30 = max( ( - nodeVar84.z ), 0.0 );
				nodeVar85 = ( - nodeConst30 );

			} else {

				let nodeConst30 = max( ( - nodeVar84.z ), 0.0 );
				nodeVar85 = nodeConst30;

			}

			nodeVar84.x = ( nodeVar84.x + nodeVar85 );

			if ( ( nodeVar84.y >= 0.0 ) ) {

				let nodeConst30 = max( ( - nodeVar84.z ), 0.0 );
				nodeVar86 = ( - nodeConst30 );

			} else {

				let nodeConst30 = max( ( - nodeVar84.z ), 0.0 );
				nodeVar86 = nodeConst30;

			}

			nodeVar84.y = ( nodeVar84.y + nodeVar86 );
			nodeVar87 = vec3<f32>( nodeVar83, ( ( 1.0 - abs( nodeVar83.x ) ) - abs( nodeVar83.y ) ) );

			if ( ( nodeVar87.x >= 0.0 ) ) {

				let nodeConst31 = max( ( - nodeVar87.z ), 0.0 );
				nodeVar88 = ( - nodeConst31 );

			} else {

				let nodeConst31 = max( ( - nodeVar87.z ), 0.0 );
				nodeVar88 = nodeConst31;

			}

			nodeVar87.x = ( nodeVar87.x + nodeVar88 );

			if ( ( nodeVar87.y >= 0.0 ) ) {

				let nodeConst31 = max( ( - nodeVar87.z ), 0.0 );
				nodeVar89 = ( - nodeConst31 );

			} else {

				let nodeConst31 = max( ( - nodeVar87.z ), 0.0 );
				nodeVar89 = nodeConst31;

			}

			nodeVar87.y = ( nodeVar87.y + nodeVar89 );
			let nodeConst32 = floor( ( nodeVar81.y / 256.0 ) );
			let nodeConst33 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst34 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar79 ) + vec2<f32>( 0.5 ) ) * nodeConst33 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst33 );
			let nodeConst35 = ( object.nodeUniform12 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst34.x, ( 1.0 - nodeConst34.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst36 = ( nodeConst35.xyz / vec3<f32>( nodeConst35.w ) );

			if ( ( ( ( nodeConst32 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar84 ), ( ( nodeConst36 * vec3<f32>( ( nodeVar81.x / nodeConst36.z ) ) ) - nodeVar35 ) ) ) < nodeVar42 ) ) && ( dot( normalize( nodeVar87 ), nodeVar36 ) > 0.9 ) ) ) {

				nodeVar90 = ( ( 1.0 - nodeVar41.x ) * nodeVar41.y );
				nodeVar91 = textureLoad( nodeUniform13, nodeVar79, u32( 0u ) );
				nodeVar92 = nodeVar91;
				nodeVar93 = textureLoad( nodeUniform14, nodeVar79, u32( 0u ) );
				nodeVar43 = ( nodeVar43 + ( nodeVar93 * vec4<f32>( nodeVar90 ) ) );
				nodeVar44 = ( nodeVar44 + ( nodeVar92 * vec4<f32>( nodeVar90 ) ) );
				nodeVar45 = ( nodeVar45 + ( ( nodeVar81.y - ( nodeConst32 * 256.0 ) ) * nodeVar90 ) );
				nodeVar46 = ( nodeVar46 + nodeVar90 );
				nodeVar47 = min( nodeVar47, nodeVar92.xyz );
				nodeVar48 = max( nodeVar48, nodeVar92.xyz );
				

			}

			

		}

		nodeVar94 = ( nodeVar40 + vec2<i32>( 1, 1 ) );

		if ( ( ( ( ( nodeVar94.x >= 0 ) && ( nodeVar94.y >= 0 ) ) && ( nodeVar94.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar94.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar95 = textureLoad( nodeUniform10, nodeVar94, u32( 0u ) ).xy;
			nodeVar96 = nodeVar95;
			nodeVar97 = textureLoad( nodeUniform11, nodeVar94, u32( 0u ) ).xy;
			nodeVar98 = nodeVar97;
			nodeVar99 = vec3<f32>( nodeVar98, ( ( 1.0 - abs( nodeVar98.x ) ) - abs( nodeVar98.y ) ) );

			if ( ( nodeVar99.x >= 0.0 ) ) {

				let nodeConst37 = max( ( - nodeVar99.z ), 0.0 );
				nodeVar100 = ( - nodeConst37 );

			} else {

				let nodeConst37 = max( ( - nodeVar99.z ), 0.0 );
				nodeVar100 = nodeConst37;

			}

			nodeVar99.x = ( nodeVar99.x + nodeVar100 );

			if ( ( nodeVar99.y >= 0.0 ) ) {

				let nodeConst37 = max( ( - nodeVar99.z ), 0.0 );
				nodeVar101 = ( - nodeConst37 );

			} else {

				let nodeConst37 = max( ( - nodeVar99.z ), 0.0 );
				nodeVar101 = nodeConst37;

			}

			nodeVar99.y = ( nodeVar99.y + nodeVar101 );
			nodeVar102 = vec3<f32>( nodeVar98, ( ( 1.0 - abs( nodeVar98.x ) ) - abs( nodeVar98.y ) ) );

			if ( ( nodeVar102.x >= 0.0 ) ) {

				let nodeConst38 = max( ( - nodeVar102.z ), 0.0 );
				nodeVar103 = ( - nodeConst38 );

			} else {

				let nodeConst38 = max( ( - nodeVar102.z ), 0.0 );
				nodeVar103 = nodeConst38;

			}

			nodeVar102.x = ( nodeVar102.x + nodeVar103 );

			if ( ( nodeVar102.y >= 0.0 ) ) {

				let nodeConst38 = max( ( - nodeVar102.z ), 0.0 );
				nodeVar104 = ( - nodeConst38 );

			} else {

				let nodeConst38 = max( ( - nodeVar102.z ), 0.0 );
				nodeVar104 = nodeConst38;

			}

			nodeVar102.y = ( nodeVar102.y + nodeVar104 );
			let nodeConst39 = floor( ( nodeVar96.y / 256.0 ) );
			let nodeConst40 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst41 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar94 ) + vec2<f32>( 0.5 ) ) * nodeConst40 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst40 );
			let nodeConst42 = ( object.nodeUniform12 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst41.x, ( 1.0 - nodeConst41.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst43 = ( nodeConst42.xyz / vec3<f32>( nodeConst42.w ) );

			if ( ( ( ( nodeConst39 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar99 ), ( ( nodeConst43 * vec3<f32>( ( nodeVar96.x / nodeConst43.z ) ) ) - nodeVar35 ) ) ) < nodeVar42 ) ) && ( dot( normalize( nodeVar102 ), nodeVar36 ) > 0.9 ) ) ) {

				nodeVar105 = ( nodeVar41.x * nodeVar41.y );
				nodeVar106 = textureLoad( nodeUniform13, nodeVar94, u32( 0u ) );
				nodeVar107 = nodeVar106;
				nodeVar108 = textureLoad( nodeUniform14, nodeVar94, u32( 0u ) );
				nodeVar43 = ( nodeVar43 + ( nodeVar108 * vec4<f32>( nodeVar105 ) ) );
				nodeVar44 = ( nodeVar44 + ( nodeVar107 * vec4<f32>( nodeVar105 ) ) );
				nodeVar45 = ( nodeVar45 + ( ( nodeVar96.y - ( nodeConst39 * 256.0 ) ) * nodeVar105 ) );
				nodeVar46 = ( nodeVar46 + nodeVar105 );
				nodeVar47 = min( nodeVar47, nodeVar107.xyz );
				nodeVar48 = max( nodeVar48, nodeVar107.xyz );
				

			}

			

		}


		if ( ( nodeVar46 > 0.01 ) ) {

			nodeVar109 = ( nodeVar43 / vec4<f32>( nodeVar46 ) );
			nodeVar110 = ( nodeVar44 / vec4<f32>( nodeVar46 ) );
			nodeVar111 = min( ( ( nodeVar45 / nodeVar46 ) + 1.0 ), object.nodeUniform15 );
			let nodeConst44 = ( nodeVar17.xyz - nodeVar16.xyz );
			let nodeConst45 = min( nodeVar111, 4.0 );
			nodeVar10 = mix( nodeVar8.xyz, clamp( nodeVar110.xyz, ( nodeVar16.xyz - nodeConst44 ), ( nodeVar17.xyz + nodeConst44 ) ), ( ( nodeConst45 - 1.0 ) / nodeConst45 ) );
			let nodeConst46 = ( abs( ( nodeVar109.xyz - nodeVar10 ) ) / ( max( max( ( nodeVar48 - nodeVar47 ), nodeConst44 ), ( nodeVar10 * vec3<f32>( 0.05 ) ) ) + vec3<f32>( 0.001 ) ) );
			nodeVar112 = smoothstep( 1.0, 2.0, max( max( nodeConst46.x, nodeConst46.y ), nodeConst46.z ) );
			nodeVar111 = mix( nodeVar111, 1.0, nodeVar112 );
			nodeVar10 = mix( nodeVar10, nodeVar8.xyz, nodeVar112 );
			nodeVar113 = ( 1.0 / nodeVar111 );
			let nodeConst47 = ( nodeVar17.w - nodeVar16.w );
			nodeVar9 = mix( vec4<f32>( clamp( nodeVar109.xyz, min( min( nodeVar47, nodeVar10 ), nodeVar8.xyz ), max( max( nodeVar48, nodeVar10 ), nodeVar8.xyz ) ), clamp( nodeVar109.w, ( nodeVar16.w - nodeConst47 ), ( nodeVar17.w + nodeConst47 ) ) ), nodeVar8, nodeVar113 );
			let nodeConst48 = ( dot( nodeVar8.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - dot( nodeVar109.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) );
			nodeVar11 = ( ( 1.0 - nodeVar113 ) * ( nodeVar110.w + ( ( nodeVar113 * nodeConst48 ) * nodeConst48 ) ) );
			nodeVar12 = nodeVar111;
			

		}

		

	}


	if ( ( nodeConst5.w > 0.0 ) ) {

		nodeVar115 = nodeConst5.z;

	} else {

		nodeVar115 = 0.0;

	}


	if ( ( nodeVar4.w > 0.0 ) ) {

		nodeVar116 = nodeVar12;

	} else {

		nodeVar116 = 0.0;

	}


	if ( ( nodeConst6.xyz.z < 0.0 ) ) {

		let nodeConst49 = ( nodeConst6.xyz.xy / vec2<f32>( ( ( abs( nodeConst6.xyz.x ) + abs( nodeConst6.xyz.y ) ) + abs( nodeConst6.xyz.z ) ) ) );

		if ( ( nodeConst49.x >= 0.0 ) ) {

			nodeVar118 = 1.0;

		} else {

			nodeVar118 = -1.0;

		}


		if ( ( nodeConst49.y >= 0.0 ) ) {

			nodeVar119 = 1.0;

		} else {

			nodeVar119 = -1.0;

		}

		nodeVar117 = ( ( vec2<f32>( 1.0 ) - abs( nodeConst49.yx ) ) * vec2<f32>( nodeVar118, nodeVar119 ) );

	} else {

		let nodeConst49 = ( nodeConst6.xyz.xy / vec2<f32>( ( ( abs( nodeConst6.xyz.x ) + abs( nodeConst6.xyz.y ) ) + abs( nodeConst6.xyz.z ) ) ) );
		nodeVar117 = nodeConst49;

	}

	nodeVar114 = StructType0( nodeVar9, vec4<f32>( nodeVar10, mix( max( ( nodeVar15 - ( nodeVar14 * nodeVar14 ) ), 0.0 ), nodeVar11, clamp( ( ( nodeVar12 - 1.0 ) / 3.0 ), 0.0, 1.0 ) ) ), vec4<f32>( nodeVar115, ( ( nodeConst5.w * 256.0 ) + nodeVar116 ), 0.0, 0.0 ), vec4<f32>( nodeVar117, nodeConst6.w, nodeVar13 ) );
	output.m0 = nodeVar114.m0;
	output.m1 = nodeVar114.m1;
	output.m2 = nodeVar114.m2;
	output.m3 = nodeVar114.m3;

	// result

	return output;

}
