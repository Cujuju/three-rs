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
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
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
var<private> nodeVar32 : bool;
var<private> nodeVar33 : vec3<f32>;
var<private> nodeVar34 : vec3<f32>;
var<private> nodeVar35 : vec4<f32>;
var<private> nodeVar36 : vec2<f32>;
var<private> nodeVar37 : vec2<f32>;
var<private> nodeVar38 : vec2<i32>;
var<private> nodeVar39 : vec2<f32>;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : vec4<f32>;
var<private> nodeVar42 : vec4<f32>;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : vec3<f32>;
var<private> nodeVar46 : vec3<f32>;
var<private> nodeVar47 : vec2<i32>;
var<private> nodeVar48 : vec2<f32>;
var<private> nodeVar49 : vec2<f32>;
var<private> nodeVar50 : vec2<f32>;
var<private> nodeVar51 : vec2<f32>;
var<private> nodeVar52 : vec3<f32>;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : f32;
var<private> nodeVar55 : vec3<f32>;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : f32;
var<private> nodeVar59 : vec4<f32>;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec2<i32>;
var<private> nodeVar63 : vec2<f32>;
var<private> nodeVar64 : vec2<f32>;
var<private> nodeVar65 : vec2<f32>;
var<private> nodeVar66 : vec2<f32>;
var<private> nodeVar67 : vec3<f32>;
var<private> nodeVar68 : f32;
var<private> nodeVar69 : f32;
var<private> nodeVar70 : vec3<f32>;
var<private> nodeVar71 : f32;
var<private> nodeVar72 : f32;
var<private> nodeVar73 : f32;
var<private> nodeVar74 : vec4<f32>;
var<private> nodeVar75 : vec4<f32>;
var<private> nodeVar76 : vec4<f32>;
var<private> nodeVar77 : vec2<i32>;
var<private> nodeVar78 : vec2<f32>;
var<private> nodeVar79 : vec2<f32>;
var<private> nodeVar80 : vec2<f32>;
var<private> nodeVar81 : vec2<f32>;
var<private> nodeVar82 : vec3<f32>;
var<private> nodeVar83 : f32;
var<private> nodeVar84 : f32;
var<private> nodeVar85 : vec3<f32>;
var<private> nodeVar86 : f32;
var<private> nodeVar87 : f32;
var<private> nodeVar88 : f32;
var<private> nodeVar89 : vec4<f32>;
var<private> nodeVar90 : vec4<f32>;
var<private> nodeVar91 : vec4<f32>;
var<private> nodeVar92 : vec2<i32>;
var<private> nodeVar93 : vec2<f32>;
var<private> nodeVar94 : vec2<f32>;
var<private> nodeVar95 : vec2<f32>;
var<private> nodeVar96 : vec2<f32>;
var<private> nodeVar97 : vec3<f32>;
var<private> nodeVar98 : f32;
var<private> nodeVar99 : f32;
var<private> nodeVar100 : vec3<f32>;
var<private> nodeVar101 : f32;
var<private> nodeVar102 : f32;
var<private> nodeVar103 : f32;
var<private> nodeVar104 : vec4<f32>;
var<private> nodeVar105 : vec4<f32>;
var<private> nodeVar106 : vec4<f32>;
var<private> nodeVar107 : vec4<f32>;
var<private> nodeVar108 : vec4<f32>;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : f32;
var<private> nodeVar111 : f32;
var<private> nodeVar112 : StructType0;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : f32;
var<private> nodeVar115 : vec2<f32>;
var<private> nodeVar116 : f32;
var<private> nodeVar117 : f32;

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
	let nodeConst6 = vec4<f32>( nodeVar5.xyz, 1.0 );
	nodeVar6 = nodeConst6;
	nodeVar7 = textureLoad( nodeUniform4, nodeConst0, u32( 0u ) );
	let nodeConst7 = nodeVar7;
	nodeVar8 = vec4<f32>( nodeConst7.xyz, nodeConst7.w );
	nodeVar9 = nodeVar8;
	nodeVar10 = nodeVar8.xyz;
	nodeVar11 = 0.0;
	nodeVar12 = 1.0;
	nodeVar13 = 1.0;
	nodeVar14 = nodeVar8;
	nodeVar15 = nodeVar8;
	nodeVar16 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst8 = nodeVar16;
	nodeVar17 = vec4<f32>( nodeConst8.xyz, nodeConst8.w );
	nodeVar14 = min( nodeVar14, nodeVar17 );
	nodeVar15 = max( nodeVar15, nodeVar17 );
	nodeVar18 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( -1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst9 = nodeVar18;
	nodeVar19 = vec4<f32>( nodeConst9.xyz, nodeConst9.w );
	nodeVar14 = min( nodeVar14, nodeVar19 );
	nodeVar15 = max( nodeVar15, nodeVar19 );
	nodeVar20 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 0, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst10 = nodeVar20;
	nodeVar21 = vec4<f32>( nodeConst10.xyz, nodeConst10.w );
	nodeVar14 = min( nodeVar14, nodeVar21 );
	nodeVar15 = max( nodeVar15, nodeVar21 );
	nodeVar22 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 0, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst11 = nodeVar22;
	nodeVar23 = vec4<f32>( nodeConst11.xyz, nodeConst11.w );
	nodeVar14 = min( nodeVar14, nodeVar23 );
	nodeVar15 = max( nodeVar15, nodeVar23 );
	nodeVar24 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst12 = nodeVar24;
	nodeVar25 = vec4<f32>( nodeConst12.xyz, nodeConst12.w );
	nodeVar14 = min( nodeVar14, nodeVar25 );
	nodeVar15 = max( nodeVar15, nodeVar25 );
	nodeVar26 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( -1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst13 = nodeVar26;
	nodeVar27 = vec4<f32>( nodeConst13.xyz, nodeConst13.w );
	nodeVar14 = min( nodeVar14, nodeVar27 );
	nodeVar15 = max( nodeVar15, nodeVar27 );
	nodeVar28 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( 1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst14 = nodeVar28;
	nodeVar29 = vec4<f32>( nodeConst14.xyz, nodeConst14.w );
	nodeVar14 = min( nodeVar14, nodeVar29 );
	nodeVar15 = max( nodeVar15, nodeVar29 );
	nodeVar30 = textureLoad( nodeUniform4, clamp( ( nodeConst0 + vec2<i32>( -1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform0 ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst15 = nodeVar30;
	nodeVar31 = vec4<f32>( nodeConst15.xyz, nodeConst15.w );
	nodeVar14 = min( nodeVar14, nodeVar31 );
	nodeVar15 = max( nodeVar15, nodeVar31 );
	nodeVar14 = min( nodeVar14, nodeVar8 );
	nodeVar15 = max( nodeVar15, nodeVar8 );
	nodeVar32 = bool( object.nodeUniform5 );

	if ( ( ( nodeVar4.w > 0.0 ) && nodeVar32 ) ) {

		nodeVar33 = ( object.nodeUniform6 * ( object.nodeUniform7 * vec4<f32>( nodeVar4.xyz, 1.0 ) ) ).xyz;
		nodeVar34 = normalize( ( object.nodeUniform6 * ( object.nodeUniform7 * vec4<f32>( nodeVar6.xyz, 0.0 ) ) ).xyz );
		nodeVar35 = textureSample( nodeUniform8, nodeUniform8_sampler, nodeConst3 );
		nodeVar36 = ( ( nodeVar0 - ( nodeVar35.xy * vec2<f32>( 0.5, -0.5 ) ) ) + object.nodeUniform9 );
		nodeVar37 = ( ( nodeVar36 * object.nodeUniform0 ) - vec2<f32>( 0.5 ) );
		nodeVar38 = vec2<i32>( floor( nodeVar37 ) );
		nodeVar39 = ( nodeVar37 - floor( nodeVar37 ) );
		nodeVar40 = ( abs( nodeVar33.z ) * 0.02 );
		nodeVar41 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar42 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar43 = 0.0;
		nodeVar44 = 0.0;
		nodeVar45 = vec3<f32>( 1000000000.0, 1000000000.0, 1000000000.0 );
		nodeVar46 = vec3<f32>( -1000000000.0, -1000000000.0, -1000000000.0 );
		nodeVar47 = ( nodeVar38 + vec2<i32>( 0, 0 ) );

		if ( ( ( ( ( nodeVar47.x >= 0 ) && ( nodeVar47.y >= 0 ) ) && ( nodeVar47.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar47.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar48 = textureLoad( nodeUniform10, nodeVar47, u32( 0u ) ).xy;
			nodeVar49 = nodeVar48;
			nodeVar50 = textureLoad( nodeUniform11, nodeVar47, u32( 0u ) ).xy;
			nodeVar51 = nodeVar50;
			nodeVar52 = vec3<f32>( nodeVar51, ( ( 1.0 - abs( nodeVar51.x ) ) - abs( nodeVar51.y ) ) );

			if ( ( nodeVar52.x >= 0.0 ) ) {

				let nodeConst16 = max( ( - nodeVar52.z ), 0.0 );
				nodeVar53 = ( - nodeConst16 );

			} else {

				let nodeConst16 = max( ( - nodeVar52.z ), 0.0 );
				nodeVar53 = nodeConst16;

			}

			nodeVar52.x = ( nodeVar52.x + nodeVar53 );

			if ( ( nodeVar52.y >= 0.0 ) ) {

				let nodeConst16 = max( ( - nodeVar52.z ), 0.0 );
				nodeVar54 = ( - nodeConst16 );

			} else {

				let nodeConst16 = max( ( - nodeVar52.z ), 0.0 );
				nodeVar54 = nodeConst16;

			}

			nodeVar52.y = ( nodeVar52.y + nodeVar54 );
			nodeVar55 = vec3<f32>( nodeVar51, ( ( 1.0 - abs( nodeVar51.x ) ) - abs( nodeVar51.y ) ) );

			if ( ( nodeVar55.x >= 0.0 ) ) {

				let nodeConst17 = max( ( - nodeVar55.z ), 0.0 );
				nodeVar56 = ( - nodeConst17 );

			} else {

				let nodeConst17 = max( ( - nodeVar55.z ), 0.0 );
				nodeVar56 = nodeConst17;

			}

			nodeVar55.x = ( nodeVar55.x + nodeVar56 );

			if ( ( nodeVar55.y >= 0.0 ) ) {

				let nodeConst17 = max( ( - nodeVar55.z ), 0.0 );
				nodeVar57 = ( - nodeConst17 );

			} else {

				let nodeConst17 = max( ( - nodeVar55.z ), 0.0 );
				nodeVar57 = nodeConst17;

			}

			nodeVar55.y = ( nodeVar55.y + nodeVar57 );
			let nodeConst18 = floor( ( nodeVar49.y / 256.0 ) );
			let nodeConst19 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst20 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar47 ) + vec2<f32>( 0.5 ) ) * nodeConst19 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst19 );
			let nodeConst21 = ( object.nodeUniform12 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst20.x, ( 1.0 - nodeConst20.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst22 = ( nodeConst21.xyz / vec3<f32>( nodeConst21.w ) );

			if ( ( ( ( nodeConst18 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar52 ), ( ( nodeConst22 * vec3<f32>( ( nodeVar49.x / nodeConst22.z ) ) ) - nodeVar33 ) ) ) < nodeVar40 ) ) && ( dot( normalize( nodeVar55 ), nodeVar34 ) > 0.9 ) ) ) {

				nodeVar58 = ( ( 1.0 - nodeVar39.x ) * ( 1.0 - nodeVar39.y ) );
				nodeVar59 = textureLoad( nodeUniform13, nodeVar47, u32( 0u ) );
				nodeVar60 = nodeVar59;
				nodeVar61 = textureLoad( nodeUniform14, nodeVar47, u32( 0u ) );
				nodeVar41 = ( nodeVar41 + ( nodeVar61 * vec4<f32>( nodeVar58 ) ) );
				nodeVar42 = ( nodeVar42 + ( nodeVar60 * vec4<f32>( nodeVar58 ) ) );
				nodeVar43 = ( nodeVar43 + ( ( nodeVar49.y - ( nodeConst18 * 256.0 ) ) * nodeVar58 ) );
				nodeVar44 = ( nodeVar44 + nodeVar58 );
				nodeVar45 = min( nodeVar45, nodeVar60.xyz );
				nodeVar46 = max( nodeVar46, nodeVar60.xyz );
				

			}

			

		}

		nodeVar62 = ( nodeVar38 + vec2<i32>( 1, 0 ) );

		if ( ( ( ( ( nodeVar62.x >= 0 ) && ( nodeVar62.y >= 0 ) ) && ( nodeVar62.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar62.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar63 = textureLoad( nodeUniform10, nodeVar62, u32( 0u ) ).xy;
			nodeVar64 = nodeVar63;
			nodeVar65 = textureLoad( nodeUniform11, nodeVar62, u32( 0u ) ).xy;
			nodeVar66 = nodeVar65;
			nodeVar67 = vec3<f32>( nodeVar66, ( ( 1.0 - abs( nodeVar66.x ) ) - abs( nodeVar66.y ) ) );

			if ( ( nodeVar67.x >= 0.0 ) ) {

				let nodeConst23 = max( ( - nodeVar67.z ), 0.0 );
				nodeVar68 = ( - nodeConst23 );

			} else {

				let nodeConst23 = max( ( - nodeVar67.z ), 0.0 );
				nodeVar68 = nodeConst23;

			}

			nodeVar67.x = ( nodeVar67.x + nodeVar68 );

			if ( ( nodeVar67.y >= 0.0 ) ) {

				let nodeConst23 = max( ( - nodeVar67.z ), 0.0 );
				nodeVar69 = ( - nodeConst23 );

			} else {

				let nodeConst23 = max( ( - nodeVar67.z ), 0.0 );
				nodeVar69 = nodeConst23;

			}

			nodeVar67.y = ( nodeVar67.y + nodeVar69 );
			nodeVar70 = vec3<f32>( nodeVar66, ( ( 1.0 - abs( nodeVar66.x ) ) - abs( nodeVar66.y ) ) );

			if ( ( nodeVar70.x >= 0.0 ) ) {

				let nodeConst24 = max( ( - nodeVar70.z ), 0.0 );
				nodeVar71 = ( - nodeConst24 );

			} else {

				let nodeConst24 = max( ( - nodeVar70.z ), 0.0 );
				nodeVar71 = nodeConst24;

			}

			nodeVar70.x = ( nodeVar70.x + nodeVar71 );

			if ( ( nodeVar70.y >= 0.0 ) ) {

				let nodeConst24 = max( ( - nodeVar70.z ), 0.0 );
				nodeVar72 = ( - nodeConst24 );

			} else {

				let nodeConst24 = max( ( - nodeVar70.z ), 0.0 );
				nodeVar72 = nodeConst24;

			}

			nodeVar70.y = ( nodeVar70.y + nodeVar72 );
			let nodeConst25 = floor( ( nodeVar64.y / 256.0 ) );
			let nodeConst26 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst27 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar62 ) + vec2<f32>( 0.5 ) ) * nodeConst26 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst26 );
			let nodeConst28 = ( object.nodeUniform12 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst27.x, ( 1.0 - nodeConst27.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst29 = ( nodeConst28.xyz / vec3<f32>( nodeConst28.w ) );

			if ( ( ( ( nodeConst25 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar67 ), ( ( nodeConst29 * vec3<f32>( ( nodeVar64.x / nodeConst29.z ) ) ) - nodeVar33 ) ) ) < nodeVar40 ) ) && ( dot( normalize( nodeVar70 ), nodeVar34 ) > 0.9 ) ) ) {

				nodeVar73 = ( nodeVar39.x * ( 1.0 - nodeVar39.y ) );
				nodeVar74 = textureLoad( nodeUniform13, nodeVar62, u32( 0u ) );
				nodeVar75 = nodeVar74;
				nodeVar76 = textureLoad( nodeUniform14, nodeVar62, u32( 0u ) );
				nodeVar41 = ( nodeVar41 + ( nodeVar76 * vec4<f32>( nodeVar73 ) ) );
				nodeVar42 = ( nodeVar42 + ( nodeVar75 * vec4<f32>( nodeVar73 ) ) );
				nodeVar43 = ( nodeVar43 + ( ( nodeVar64.y - ( nodeConst25 * 256.0 ) ) * nodeVar73 ) );
				nodeVar44 = ( nodeVar44 + nodeVar73 );
				nodeVar45 = min( nodeVar45, nodeVar75.xyz );
				nodeVar46 = max( nodeVar46, nodeVar75.xyz );
				

			}

			

		}

		nodeVar77 = ( nodeVar38 + vec2<i32>( 0, 1 ) );

		if ( ( ( ( ( nodeVar77.x >= 0 ) && ( nodeVar77.y >= 0 ) ) && ( nodeVar77.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar77.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar78 = textureLoad( nodeUniform10, nodeVar77, u32( 0u ) ).xy;
			nodeVar79 = nodeVar78;
			nodeVar80 = textureLoad( nodeUniform11, nodeVar77, u32( 0u ) ).xy;
			nodeVar81 = nodeVar80;
			nodeVar82 = vec3<f32>( nodeVar81, ( ( 1.0 - abs( nodeVar81.x ) ) - abs( nodeVar81.y ) ) );

			if ( ( nodeVar82.x >= 0.0 ) ) {

				let nodeConst30 = max( ( - nodeVar82.z ), 0.0 );
				nodeVar83 = ( - nodeConst30 );

			} else {

				let nodeConst30 = max( ( - nodeVar82.z ), 0.0 );
				nodeVar83 = nodeConst30;

			}

			nodeVar82.x = ( nodeVar82.x + nodeVar83 );

			if ( ( nodeVar82.y >= 0.0 ) ) {

				let nodeConst30 = max( ( - nodeVar82.z ), 0.0 );
				nodeVar84 = ( - nodeConst30 );

			} else {

				let nodeConst30 = max( ( - nodeVar82.z ), 0.0 );
				nodeVar84 = nodeConst30;

			}

			nodeVar82.y = ( nodeVar82.y + nodeVar84 );
			nodeVar85 = vec3<f32>( nodeVar81, ( ( 1.0 - abs( nodeVar81.x ) ) - abs( nodeVar81.y ) ) );

			if ( ( nodeVar85.x >= 0.0 ) ) {

				let nodeConst31 = max( ( - nodeVar85.z ), 0.0 );
				nodeVar86 = ( - nodeConst31 );

			} else {

				let nodeConst31 = max( ( - nodeVar85.z ), 0.0 );
				nodeVar86 = nodeConst31;

			}

			nodeVar85.x = ( nodeVar85.x + nodeVar86 );

			if ( ( nodeVar85.y >= 0.0 ) ) {

				let nodeConst31 = max( ( - nodeVar85.z ), 0.0 );
				nodeVar87 = ( - nodeConst31 );

			} else {

				let nodeConst31 = max( ( - nodeVar85.z ), 0.0 );
				nodeVar87 = nodeConst31;

			}

			nodeVar85.y = ( nodeVar85.y + nodeVar87 );
			let nodeConst32 = floor( ( nodeVar79.y / 256.0 ) );
			let nodeConst33 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst34 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar77 ) + vec2<f32>( 0.5 ) ) * nodeConst33 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst33 );
			let nodeConst35 = ( object.nodeUniform12 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst34.x, ( 1.0 - nodeConst34.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst36 = ( nodeConst35.xyz / vec3<f32>( nodeConst35.w ) );

			if ( ( ( ( nodeConst32 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar82 ), ( ( nodeConst36 * vec3<f32>( ( nodeVar79.x / nodeConst36.z ) ) ) - nodeVar33 ) ) ) < nodeVar40 ) ) && ( dot( normalize( nodeVar85 ), nodeVar34 ) > 0.9 ) ) ) {

				nodeVar88 = ( ( 1.0 - nodeVar39.x ) * nodeVar39.y );
				nodeVar89 = textureLoad( nodeUniform13, nodeVar77, u32( 0u ) );
				nodeVar90 = nodeVar89;
				nodeVar91 = textureLoad( nodeUniform14, nodeVar77, u32( 0u ) );
				nodeVar41 = ( nodeVar41 + ( nodeVar91 * vec4<f32>( nodeVar88 ) ) );
				nodeVar42 = ( nodeVar42 + ( nodeVar90 * vec4<f32>( nodeVar88 ) ) );
				nodeVar43 = ( nodeVar43 + ( ( nodeVar79.y - ( nodeConst32 * 256.0 ) ) * nodeVar88 ) );
				nodeVar44 = ( nodeVar44 + nodeVar88 );
				nodeVar45 = min( nodeVar45, nodeVar90.xyz );
				nodeVar46 = max( nodeVar46, nodeVar90.xyz );
				

			}

			

		}

		nodeVar92 = ( nodeVar38 + vec2<i32>( 1, 1 ) );

		if ( ( ( ( ( nodeVar92.x >= 0 ) && ( nodeVar92.y >= 0 ) ) && ( nodeVar92.x < vec2<i32>( object.nodeUniform0 ).x ) ) && ( nodeVar92.y < vec2<i32>( object.nodeUniform0 ).y ) ) ) {

			nodeVar93 = textureLoad( nodeUniform10, nodeVar92, u32( 0u ) ).xy;
			nodeVar94 = nodeVar93;
			nodeVar95 = textureLoad( nodeUniform11, nodeVar92, u32( 0u ) ).xy;
			nodeVar96 = nodeVar95;
			nodeVar97 = vec3<f32>( nodeVar96, ( ( 1.0 - abs( nodeVar96.x ) ) - abs( nodeVar96.y ) ) );

			if ( ( nodeVar97.x >= 0.0 ) ) {

				let nodeConst37 = max( ( - nodeVar97.z ), 0.0 );
				nodeVar98 = ( - nodeConst37 );

			} else {

				let nodeConst37 = max( ( - nodeVar97.z ), 0.0 );
				nodeVar98 = nodeConst37;

			}

			nodeVar97.x = ( nodeVar97.x + nodeVar98 );

			if ( ( nodeVar97.y >= 0.0 ) ) {

				let nodeConst37 = max( ( - nodeVar97.z ), 0.0 );
				nodeVar99 = ( - nodeConst37 );

			} else {

				let nodeConst37 = max( ( - nodeVar97.z ), 0.0 );
				nodeVar99 = nodeConst37;

			}

			nodeVar97.y = ( nodeVar97.y + nodeVar99 );
			nodeVar100 = vec3<f32>( nodeVar96, ( ( 1.0 - abs( nodeVar96.x ) ) - abs( nodeVar96.y ) ) );

			if ( ( nodeVar100.x >= 0.0 ) ) {

				let nodeConst38 = max( ( - nodeVar100.z ), 0.0 );
				nodeVar101 = ( - nodeConst38 );

			} else {

				let nodeConst38 = max( ( - nodeVar100.z ), 0.0 );
				nodeVar101 = nodeConst38;

			}

			nodeVar100.x = ( nodeVar100.x + nodeVar101 );

			if ( ( nodeVar100.y >= 0.0 ) ) {

				let nodeConst38 = max( ( - nodeVar100.z ), 0.0 );
				nodeVar102 = ( - nodeConst38 );

			} else {

				let nodeConst38 = max( ( - nodeVar100.z ), 0.0 );
				nodeVar102 = nodeConst38;

			}

			nodeVar100.y = ( nodeVar100.y + nodeVar102 );
			let nodeConst39 = floor( ( nodeVar94.y / 256.0 ) );
			let nodeConst40 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
			let nodeConst41 = ( ( vec2<f32>( vec2<i32>( ( ( ( vec2<f32>( nodeVar92 ) + vec2<f32>( 0.5 ) ) * nodeConst40 ) / object.nodeUniform0 ) ) ) + vec2<f32>( 0.5 ) ) / nodeConst40 );
			let nodeConst42 = ( object.nodeUniform12 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst41.x, ( 1.0 - nodeConst41.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
			let nodeConst43 = ( nodeConst42.xyz / vec3<f32>( nodeConst42.w ) );

			if ( ( ( ( nodeConst39 == nodeVar4.w ) && ( abs( dot( normalize( nodeVar97 ), ( ( nodeConst43 * vec3<f32>( ( nodeVar94.x / nodeConst43.z ) ) ) - nodeVar33 ) ) ) < nodeVar40 ) ) && ( dot( normalize( nodeVar100 ), nodeVar34 ) > 0.9 ) ) ) {

				nodeVar103 = ( nodeVar39.x * nodeVar39.y );
				nodeVar104 = textureLoad( nodeUniform13, nodeVar92, u32( 0u ) );
				nodeVar105 = nodeVar104;
				nodeVar106 = textureLoad( nodeUniform14, nodeVar92, u32( 0u ) );
				nodeVar41 = ( nodeVar41 + ( nodeVar106 * vec4<f32>( nodeVar103 ) ) );
				nodeVar42 = ( nodeVar42 + ( nodeVar105 * vec4<f32>( nodeVar103 ) ) );
				nodeVar43 = ( nodeVar43 + ( ( nodeVar94.y - ( nodeConst39 * 256.0 ) ) * nodeVar103 ) );
				nodeVar44 = ( nodeVar44 + nodeVar103 );
				nodeVar45 = min( nodeVar45, nodeVar105.xyz );
				nodeVar46 = max( nodeVar46, nodeVar105.xyz );
				

			}

			

		}


		if ( ( nodeVar44 > 0.01 ) ) {

			nodeVar107 = ( nodeVar41 / vec4<f32>( nodeVar44 ) );
			nodeVar108 = ( nodeVar42 / vec4<f32>( nodeVar44 ) );
			nodeVar109 = min( ( ( nodeVar43 / nodeVar44 ) + 1.0 ), object.nodeUniform15 );
			let nodeConst44 = ( nodeVar15.xyz - nodeVar14.xyz );
			let nodeConst45 = min( nodeVar109, 4.0 );
			nodeVar10 = mix( nodeVar8.xyz, clamp( nodeVar108.xyz, ( nodeVar14.xyz - nodeConst44 ), ( nodeVar15.xyz + nodeConst44 ) ), ( ( nodeConst45 - 1.0 ) / nodeConst45 ) );
			let nodeConst46 = ( abs( ( nodeVar107.xyz - nodeVar10 ) ) / ( max( max( ( nodeVar46 - nodeVar45 ), nodeConst44 ), ( nodeVar10 * vec3<f32>( 0.05 ) ) ) + vec3<f32>( 0.001 ) ) );
			nodeVar110 = smoothstep( 1.0, 2.0, max( max( nodeConst46.x, nodeConst46.y ), nodeConst46.z ) );
			nodeVar109 = mix( nodeVar109, 1.0, nodeVar110 );
			nodeVar10 = mix( nodeVar10, nodeVar8.xyz, nodeVar110 );
			nodeVar111 = ( 1.0 / nodeVar109 );
			let nodeConst47 = ( nodeVar15.w - nodeVar14.w );
			nodeVar9 = mix( vec4<f32>( clamp( nodeVar107.xyz, min( min( nodeVar45, nodeVar10 ), nodeVar8.xyz ), max( max( nodeVar46, nodeVar10 ), nodeVar8.xyz ) ), clamp( nodeVar107.w, ( nodeVar14.w - nodeConst47 ), ( nodeVar15.w + nodeConst47 ) ) ), nodeVar8, nodeVar111 );
			let nodeConst48 = ( dot( nodeVar8.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - dot( nodeVar107.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) );
			nodeVar11 = ( ( 1.0 - nodeVar111 ) * ( nodeVar108.w + ( ( nodeVar111 * nodeConst48 ) * nodeConst48 ) ) );
			nodeVar12 = nodeVar109;
			

		}

		

	}


	if ( ( nodeConst5.w > 0.0 ) ) {

		nodeVar113 = nodeConst5.z;

	} else {

		nodeVar113 = 0.0;

	}


	if ( ( nodeVar4.w > 0.0 ) ) {

		nodeVar114 = nodeVar12;

	} else {

		nodeVar114 = 0.0;

	}


	if ( ( nodeConst6.xyz.z < 0.0 ) ) {

		let nodeConst49 = ( nodeConst6.xyz.xy / vec2<f32>( ( ( abs( nodeConst6.xyz.x ) + abs( nodeConst6.xyz.y ) ) + abs( nodeConst6.xyz.z ) ) ) );

		if ( ( nodeConst49.x >= 0.0 ) ) {

			nodeVar116 = 1.0;

		} else {

			nodeVar116 = -1.0;

		}


		if ( ( nodeConst49.y >= 0.0 ) ) {

			nodeVar117 = 1.0;

		} else {

			nodeVar117 = -1.0;

		}

		nodeVar115 = ( ( vec2<f32>( 1.0 ) - abs( nodeConst49.yx ) ) * vec2<f32>( nodeVar116, nodeVar117 ) );

	} else {

		let nodeConst49 = ( nodeConst6.xyz.xy / vec2<f32>( ( ( abs( nodeConst6.xyz.x ) + abs( nodeConst6.xyz.y ) ) + abs( nodeConst6.xyz.z ) ) ) );
		nodeVar115 = nodeConst49;

	}

	nodeVar112 = StructType0( nodeVar9, vec4<f32>( nodeVar10, nodeVar11 ), vec4<f32>( nodeVar113, ( ( nodeConst5.w * 256.0 ) + nodeVar114 ), 0.0, 0.0 ), vec4<f32>( nodeVar115, nodeConst6.w, nodeVar13 ) );
	output.m0 = nodeVar112.m0;
	output.m1 = nodeVar112.m1;
	output.m2 = nodeVar112.m2;
	output.m3 = nodeVar112.m3;

	// result

	return output;

}
