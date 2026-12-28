// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct StructType0 {
	m0 : vec4<f32>,
	m1 : vec4<f32>
};

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : vec4<f32>,
	
};
var<private> output : OutputType;

// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform4_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform4 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : vec2<f32>
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : vec2<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : bool;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : bool;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : bool;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec2<f32>;
var<private> nodeVar30 : bool;
var<private> nodeVar31 : vec2<f32>;
var<private> nodeVar32 : vec2<f32>;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec2<f32>;
var<private> nodeVar35 : bool;
var<private> nodeVar36 : vec2<f32>;
var<private> nodeVar37 : vec2<f32>;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : vec2<f32>;
var<private> nodeVar40 : bool;
var<private> nodeVar41 : vec2<f32>;
var<private> nodeVar42 : vec2<f32>;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : vec2<f32>;
var<private> nodeVar45 : bool;
var<private> nodeVar46 : vec2<f32>;
var<private> nodeVar47 : vec2<f32>;
var<private> nodeVar48 : vec4<f32>;
var<private> nodeVar49 : vec2<f32>;
var<private> nodeVar50 : bool;
var<private> nodeVar51 : vec2<f32>;
var<private> nodeVar52 : vec2<f32>;
var<private> nodeVar53 : vec4<f32>;
var<private> nodeVar54 : vec2<f32>;
var<private> nodeVar55 : bool;
var<private> nodeVar56 : vec2<f32>;
var<private> nodeVar57 : vec2<f32>;
var<private> nodeVar58 : vec4<f32>;
var<private> nodeVar59 : vec2<f32>;
var<private> nodeVar60 : bool;
var<private> nodeVar61 : vec2<f32>;
var<private> nodeVar62 : vec2<f32>;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : vec2<f32>;
var<private> nodeVar65 : bool;
var<private> nodeVar66 : vec2<f32>;
var<private> nodeVar67 : vec2<f32>;
var<private> nodeVar68 : vec4<f32>;
var<private> nodeVar69 : vec2<f32>;
var<private> nodeVar70 : bool;
var<private> nodeVar71 : vec2<f32>;
var<private> nodeVar72 : vec2<f32>;
var<private> nodeVar73 : vec4<f32>;
var<private> nodeVar74 : vec2<f32>;
var<private> nodeVar75 : bool;
var<private> nodeVar76 : vec2<f32>;
var<private> nodeVar77 : vec2<f32>;
var<private> nodeVar78 : vec4<f32>;
var<private> nodeVar79 : vec2<f32>;
var<private> nodeVar80 : bool;
var<private> nodeVar81 : vec2<f32>;
var<private> nodeVar82 : vec2<f32>;
var<private> nodeVar83 : vec4<f32>;
var<private> nodeVar84 : vec2<f32>;
var<private> nodeVar85 : bool;
var<private> nodeVar86 : vec2<f32>;
var<private> nodeVar87 : vec2<f32>;
var<private> nodeVar88 : vec4<f32>;
var<private> nodeVar89 : vec2<f32>;
var<private> nodeVar90 : bool;
var<private> nodeVar91 : vec2<f32>;
var<private> nodeVar92 : vec2<f32>;
var<private> nodeVar93 : vec4<f32>;
var<private> nodeVar94 : vec2<f32>;
var<private> nodeVar95 : bool;
var<private> nodeVar96 : vec2<f32>;
var<private> nodeVar97 : vec2<f32>;
var<private> nodeVar98 : vec4<f32>;
var<private> nodeVar99 : vec2<f32>;
var<private> nodeVar100 : bool;
var<private> nodeVar101 : vec2<f32>;
var<private> nodeVar102 : vec2<f32>;
var<private> nodeVar103 : vec4<f32>;
var<private> nodeVar104 : vec2<f32>;
var<private> nodeVar105 : bool;
var<private> nodeVar106 : vec2<f32>;
var<private> nodeVar107 : vec2<f32>;
var<private> nodeVar108 : vec4<f32>;
var<private> nodeVar109 : vec2<f32>;
var<private> nodeVar110 : bool;
var<private> nodeVar111 : vec2<f32>;
var<private> nodeVar112 : vec2<f32>;
var<private> nodeVar113 : vec4<f32>;
var<private> nodeVar114 : vec2<f32>;
var<private> nodeVar115 : bool;
var<private> nodeVar116 : vec2<f32>;
var<private> nodeVar117 : vec4<f32>;
var<private> nodeVar118 : vec2<f32>;
var<private> nodeVar119 : StructType0;
var<private> nodeVar120 : f32;
var<private> nodeVar121 : f32;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	let nodeConst0 = vec2<i32>( fragCoord.xy );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst0, u32( 0u ) );
	nodeVar1 = nodeVar0;
	let nodeConst1 = ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5, 0.5 ) ) / object.nodeUniform2 );
	let nodeConst2 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst1.x, ( 1.0 - nodeConst1.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
	let nodeConst3 = ( nodeConst2.xyz / vec3<f32>( nodeConst2.w ) );
	nodeVar2 = ( nodeConst3 / vec3<f32>( nodeConst3.z ) );
	let nodeConst4 = ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 1.5, 0.5 ) ) / object.nodeUniform2 );
	let nodeConst5 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst4.x, ( 1.0 - nodeConst4.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
	let nodeConst6 = ( nodeConst5.xyz / vec3<f32>( nodeConst5.w ) );
	nodeVar3 = ( ( nodeConst6 / vec3<f32>( nodeConst6.z ) ) - nodeVar2 );
	let nodeConst7 = ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5, 1.5 ) ) / object.nodeUniform2 );
	let nodeConst8 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst7.x, ( 1.0 - nodeConst7.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
	let nodeConst9 = ( nodeConst8.xyz / vec3<f32>( nodeConst8.w ) );
	nodeVar4 = ( ( nodeConst9 / vec3<f32>( nodeConst9.z ) ) - nodeVar2 );
	nodeVar5 = textureLoad( nodeUniform3, nodeConst0, u32( 0u ) ).xy;
	nodeVar6 = nodeVar5;
	nodeVar7 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst0.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst0.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar6.x ) ), floor( ( nodeVar6.y / 256.0 ) ) );
	nodeVar8 = textureLoad( nodeUniform3, nodeConst0, u32( 0u ) ).xy;
	nodeVar9 = max( ( nodeVar8.y - ( floor( ( nodeVar8.y / 256.0 ) ) * 256.0 ) ), 1.0 );
	nodeVar10 = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst10 = clamp( ( nodeConst0 + vec2<i32>( -1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar11 = textureLoad( nodeUniform3, nodeConst10, u32( 0u ) ).xy;
	nodeVar12 = nodeVar11;
	nodeVar13 = textureLoad( nodeUniform0, nodeConst10, u32( 0u ) );
	nodeVar14 = vec2<f32>( dot( nodeVar13.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar13.w );
	let nodeConst11 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst10.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst10.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar12.x ) ), floor( ( nodeVar12.y / 256.0 ) ) );
	nodeVar15 = ( ( nodeConst11.w == nodeVar7.w ) && ( abs( ( nodeConst11.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst12 = clamp( ( nodeConst0 + vec2<i32>( -2, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar16 = textureLoad( nodeUniform3, nodeConst12, u32( 0u ) ).xy;
	nodeVar17 = nodeVar16;
	nodeVar18 = textureLoad( nodeUniform0, nodeConst12, u32( 0u ) );
	nodeVar19 = vec2<f32>( dot( nodeVar18.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar18.w );
	let nodeConst13 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst12.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst12.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar17.x ) ), floor( ( nodeVar17.y / 256.0 ) ) );
	nodeVar20 = ( ( nodeConst13.w == nodeVar7.w ) && ( abs( ( nodeConst13.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst14 = clamp( ( nodeConst0 + vec2<i32>( 0, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar21 = textureLoad( nodeUniform3, nodeConst14, u32( 0u ) ).xy;
	nodeVar22 = nodeVar21;
	nodeVar23 = textureLoad( nodeUniform0, nodeConst14, u32( 0u ) );
	nodeVar24 = vec2<f32>( dot( nodeVar23.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar23.w );
	let nodeConst15 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst14.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst14.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar22.x ) ), floor( ( nodeVar22.y / 256.0 ) ) );
	nodeVar25 = ( ( nodeConst15.w == nodeVar7.w ) && ( abs( ( nodeConst15.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar15 && nodeVar20 ) && nodeVar25 ) ) {

		let nodeConst16 = ( ( nodeVar19 + nodeVar24 ) - ( nodeVar14 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst16 * nodeConst16 ), 1.0 ) );
		

	}

	let nodeConst17 = clamp( ( nodeConst0 + vec2<i32>( -1, -2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar26 = textureLoad( nodeUniform3, nodeConst17, u32( 0u ) ).xy;
	nodeVar27 = nodeVar26;
	nodeVar28 = textureLoad( nodeUniform0, nodeConst17, u32( 0u ) );
	nodeVar29 = vec2<f32>( dot( nodeVar28.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar28.w );
	let nodeConst18 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst17.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst17.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar27.x ) ), floor( ( nodeVar27.y / 256.0 ) ) );
	nodeVar30 = ( ( nodeConst18.w == nodeVar7.w ) && ( abs( ( nodeConst18.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst19 = clamp( ( nodeConst0 + vec2<i32>( -1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar31 = textureLoad( nodeUniform3, nodeConst19, u32( 0u ) ).xy;
	nodeVar32 = nodeVar31;
	nodeVar33 = textureLoad( nodeUniform0, nodeConst19, u32( 0u ) );
	nodeVar34 = vec2<f32>( dot( nodeVar33.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar33.w );
	let nodeConst20 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst19.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst19.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar32.x ) ), floor( ( nodeVar32.y / 256.0 ) ) );
	nodeVar35 = ( ( nodeConst20.w == nodeVar7.w ) && ( abs( ( nodeConst20.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar15 && nodeVar30 ) && nodeVar35 ) ) {

		let nodeConst21 = ( ( nodeVar29 + nodeVar34 ) - ( nodeVar14 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst21 * nodeConst21 ), 1.0 ) );
		

	}

	let nodeConst22 = clamp( ( nodeConst0 + vec2<i32>( 1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar36 = textureLoad( nodeUniform3, nodeConst22, u32( 0u ) ).xy;
	nodeVar37 = nodeVar36;
	nodeVar38 = textureLoad( nodeUniform0, nodeConst22, u32( 0u ) );
	nodeVar39 = vec2<f32>( dot( nodeVar38.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar38.w );
	let nodeConst23 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst22.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst22.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar37.x ) ), floor( ( nodeVar37.y / 256.0 ) ) );
	nodeVar40 = ( ( nodeConst23.w == nodeVar7.w ) && ( abs( ( nodeConst23.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar25 && nodeVar15 ) && nodeVar40 ) ) {

		let nodeConst24 = ( ( nodeVar14 + nodeVar39 ) - ( nodeVar24 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst24 * nodeConst24 ), 1.0 ) );
		

	}

	let nodeConst25 = clamp( ( nodeConst0 + vec2<i32>( 0, -2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar41 = textureLoad( nodeUniform3, nodeConst25, u32( 0u ) ).xy;
	nodeVar42 = nodeVar41;
	nodeVar43 = textureLoad( nodeUniform0, nodeConst25, u32( 0u ) );
	nodeVar44 = vec2<f32>( dot( nodeVar43.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar43.w );
	let nodeConst26 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst25.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst25.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar42.x ) ), floor( ( nodeVar42.y / 256.0 ) ) );
	nodeVar45 = ( ( nodeConst26.w == nodeVar7.w ) && ( abs( ( nodeConst26.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst27 = clamp( ( nodeConst0 + vec2<i32>( 0, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar46 = textureLoad( nodeUniform3, nodeConst27, u32( 0u ) ).xy;
	nodeVar47 = nodeVar46;
	nodeVar48 = textureLoad( nodeUniform0, nodeConst27, u32( 0u ) );
	nodeVar49 = vec2<f32>( dot( nodeVar48.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar48.w );
	let nodeConst28 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst27.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst27.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar47.x ) ), floor( ( nodeVar47.y / 256.0 ) ) );
	nodeVar50 = ( ( nodeConst28.w == nodeVar7.w ) && ( abs( ( nodeConst28.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar25 && nodeVar45 ) && nodeVar50 ) ) {

		let nodeConst29 = ( ( nodeVar44 + nodeVar49 ) - ( nodeVar24 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst29 * nodeConst29 ), 1.0 ) );
		

	}

	let nodeConst30 = clamp( ( nodeConst0 + vec2<i32>( 2, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar51 = textureLoad( nodeUniform3, nodeConst30, u32( 0u ) ).xy;
	nodeVar52 = nodeVar51;
	nodeVar53 = textureLoad( nodeUniform0, nodeConst30, u32( 0u ) );
	nodeVar54 = vec2<f32>( dot( nodeVar53.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar53.w );
	let nodeConst31 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst30.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst30.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar52.x ) ), floor( ( nodeVar52.y / 256.0 ) ) );
	nodeVar55 = ( ( nodeConst31.w == nodeVar7.w ) && ( abs( ( nodeConst31.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar40 && nodeVar25 ) && nodeVar55 ) ) {

		let nodeConst32 = ( ( nodeVar24 + nodeVar54 ) - ( nodeVar39 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst32 * nodeConst32 ), 1.0 ) );
		

	}

	let nodeConst33 = clamp( ( nodeConst0 + vec2<i32>( 1, -2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar56 = textureLoad( nodeUniform3, nodeConst33, u32( 0u ) ).xy;
	nodeVar57 = nodeVar56;
	nodeVar58 = textureLoad( nodeUniform0, nodeConst33, u32( 0u ) );
	nodeVar59 = vec2<f32>( dot( nodeVar58.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar58.w );
	let nodeConst34 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst33.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst33.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar57.x ) ), floor( ( nodeVar57.y / 256.0 ) ) );
	nodeVar60 = ( ( nodeConst34.w == nodeVar7.w ) && ( abs( ( nodeConst34.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst35 = clamp( ( nodeConst0 + vec2<i32>( 1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar61 = textureLoad( nodeUniform3, nodeConst35, u32( 0u ) ).xy;
	nodeVar62 = nodeVar61;
	nodeVar63 = textureLoad( nodeUniform0, nodeConst35, u32( 0u ) );
	nodeVar64 = vec2<f32>( dot( nodeVar63.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar63.w );
	let nodeConst36 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst35.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst35.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar62.x ) ), floor( ( nodeVar62.y / 256.0 ) ) );
	nodeVar65 = ( ( nodeConst36.w == nodeVar7.w ) && ( abs( ( nodeConst36.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar40 && nodeVar60 ) && nodeVar65 ) ) {

		let nodeConst37 = ( ( nodeVar59 + nodeVar64 ) - ( nodeVar39 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst37 * nodeConst37 ), 1.0 ) );
		

	}

	let nodeConst38 = clamp( ( nodeConst0 + vec2<i32>( -2, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar66 = textureLoad( nodeUniform3, nodeConst38, u32( 0u ) ).xy;
	nodeVar67 = nodeVar66;
	nodeVar68 = textureLoad( nodeUniform0, nodeConst38, u32( 0u ) );
	nodeVar69 = vec2<f32>( dot( nodeVar68.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar68.w );
	let nodeConst39 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst38.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst38.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar67.x ) ), floor( ( nodeVar67.y / 256.0 ) ) );
	nodeVar70 = ( ( nodeConst39.w == nodeVar7.w ) && ( abs( ( nodeConst39.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar35 && nodeVar70 ) && nodeVar50 ) ) {

		let nodeConst40 = ( ( nodeVar69 + nodeVar49 ) - ( nodeVar34 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst40 * nodeConst40 ), 1.0 ) );
		

	}

	let nodeConst41 = clamp( ( nodeConst0 + vec2<i32>( -1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar71 = textureLoad( nodeUniform3, nodeConst41, u32( 0u ) ).xy;
	nodeVar72 = nodeVar71;
	nodeVar73 = textureLoad( nodeUniform0, nodeConst41, u32( 0u ) );
	nodeVar74 = vec2<f32>( dot( nodeVar73.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar73.w );
	let nodeConst42 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst41.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst41.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar72.x ) ), floor( ( nodeVar72.y / 256.0 ) ) );
	nodeVar75 = ( ( nodeConst42.w == nodeVar7.w ) && ( abs( ( nodeConst42.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar35 && nodeVar15 ) && nodeVar75 ) ) {

		let nodeConst43 = ( ( nodeVar14 + nodeVar74 ) - ( nodeVar34 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst43 * nodeConst43 ), 1.0 ) );
		

	}


	if ( ( ( nodeVar50 && nodeVar35 ) && nodeVar65 ) ) {

		let nodeConst44 = ( ( nodeVar34 + nodeVar64 ) - ( nodeVar49 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst44 * nodeConst44 ), 1.0 ) );
		

	}

	let nodeConst45 = clamp( ( nodeConst0 + vec2<i32>( 0, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar76 = textureLoad( nodeUniform3, nodeConst45, u32( 0u ) ).xy;
	nodeVar77 = nodeVar76;
	nodeVar78 = textureLoad( nodeUniform0, nodeConst45, u32( 0u ) );
	nodeVar79 = vec2<f32>( dot( nodeVar78.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar78.w );
	let nodeConst46 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst45.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst45.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar77.x ) ), floor( ( nodeVar77.y / 256.0 ) ) );
	nodeVar80 = ( ( nodeConst46.w == nodeVar7.w ) && ( abs( ( nodeConst46.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar50 && nodeVar25 ) && nodeVar80 ) ) {

		let nodeConst47 = ( ( nodeVar24 + nodeVar79 ) - ( nodeVar49 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst47 * nodeConst47 ), 1.0 ) );
		

	}

	let nodeConst48 = clamp( ( nodeConst0 + vec2<i32>( 2, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar81 = textureLoad( nodeUniform3, nodeConst48, u32( 0u ) ).xy;
	nodeVar82 = nodeVar81;
	nodeVar83 = textureLoad( nodeUniform0, nodeConst48, u32( 0u ) );
	nodeVar84 = vec2<f32>( dot( nodeVar83.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar83.w );
	let nodeConst49 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst48.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst48.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar82.x ) ), floor( ( nodeVar82.y / 256.0 ) ) );
	nodeVar85 = ( ( nodeConst49.w == nodeVar7.w ) && ( abs( ( nodeConst49.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar65 && nodeVar50 ) && nodeVar85 ) ) {

		let nodeConst50 = ( ( nodeVar49 + nodeVar84 ) - ( nodeVar64 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst50 * nodeConst50 ), 1.0 ) );
		

	}

	let nodeConst51 = clamp( ( nodeConst0 + vec2<i32>( 1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar86 = textureLoad( nodeUniform3, nodeConst51, u32( 0u ) ).xy;
	nodeVar87 = nodeVar86;
	nodeVar88 = textureLoad( nodeUniform0, nodeConst51, u32( 0u ) );
	nodeVar89 = vec2<f32>( dot( nodeVar88.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar88.w );
	let nodeConst52 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst51.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst51.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar87.x ) ), floor( ( nodeVar87.y / 256.0 ) ) );
	nodeVar90 = ( ( nodeConst52.w == nodeVar7.w ) && ( abs( ( nodeConst52.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar65 && nodeVar40 ) && nodeVar90 ) ) {

		let nodeConst53 = ( ( nodeVar39 + nodeVar89 ) - ( nodeVar64 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst53 * nodeConst53 ), 1.0 ) );
		

	}

	let nodeConst54 = clamp( ( nodeConst0 + vec2<i32>( -2, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar91 = textureLoad( nodeUniform3, nodeConst54, u32( 0u ) ).xy;
	nodeVar92 = nodeVar91;
	nodeVar93 = textureLoad( nodeUniform0, nodeConst54, u32( 0u ) );
	nodeVar94 = vec2<f32>( dot( nodeVar93.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar93.w );
	let nodeConst55 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst54.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst54.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar92.x ) ), floor( ( nodeVar92.y / 256.0 ) ) );
	nodeVar95 = ( ( nodeConst55.w == nodeVar7.w ) && ( abs( ( nodeConst55.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar75 && nodeVar95 ) && nodeVar80 ) ) {

		let nodeConst56 = ( ( nodeVar94 + nodeVar79 ) - ( nodeVar74 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst56 * nodeConst56 ), 1.0 ) );
		

	}

	let nodeConst57 = clamp( ( nodeConst0 + vec2<i32>( -1, 2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar96 = textureLoad( nodeUniform3, nodeConst57, u32( 0u ) ).xy;
	nodeVar97 = nodeVar96;
	nodeVar98 = textureLoad( nodeUniform0, nodeConst57, u32( 0u ) );
	nodeVar99 = vec2<f32>( dot( nodeVar98.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar98.w );
	let nodeConst58 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst57.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst57.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar97.x ) ), floor( ( nodeVar97.y / 256.0 ) ) );
	nodeVar100 = ( ( nodeConst58.w == nodeVar7.w ) && ( abs( ( nodeConst58.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar75 && nodeVar35 ) && nodeVar100 ) ) {

		let nodeConst59 = ( ( nodeVar34 + nodeVar99 ) - ( nodeVar74 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst59 * nodeConst59 ), 1.0 ) );
		

	}


	if ( ( ( nodeVar80 && nodeVar75 ) && nodeVar90 ) ) {

		let nodeConst60 = ( ( nodeVar74 + nodeVar89 ) - ( nodeVar79 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst60 * nodeConst60 ), 1.0 ) );
		

	}

	let nodeConst61 = clamp( ( nodeConst0 + vec2<i32>( 0, 2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar101 = textureLoad( nodeUniform3, nodeConst61, u32( 0u ) ).xy;
	nodeVar102 = nodeVar101;
	nodeVar103 = textureLoad( nodeUniform0, nodeConst61, u32( 0u ) );
	nodeVar104 = vec2<f32>( dot( nodeVar103.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar103.w );
	let nodeConst62 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst61.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst61.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar102.x ) ), floor( ( nodeVar102.y / 256.0 ) ) );
	nodeVar105 = ( ( nodeConst62.w == nodeVar7.w ) && ( abs( ( nodeConst62.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar80 && nodeVar50 ) && nodeVar105 ) ) {

		let nodeConst63 = ( ( nodeVar49 + nodeVar104 ) - ( nodeVar79 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst63 * nodeConst63 ), 1.0 ) );
		

	}

	let nodeConst64 = clamp( ( nodeConst0 + vec2<i32>( 2, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar106 = textureLoad( nodeUniform3, nodeConst64, u32( 0u ) ).xy;
	nodeVar107 = nodeVar106;
	nodeVar108 = textureLoad( nodeUniform0, nodeConst64, u32( 0u ) );
	nodeVar109 = vec2<f32>( dot( nodeVar108.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar108.w );
	let nodeConst65 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst64.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst64.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar107.x ) ), floor( ( nodeVar107.y / 256.0 ) ) );
	nodeVar110 = ( ( nodeConst65.w == nodeVar7.w ) && ( abs( ( nodeConst65.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar90 && nodeVar80 ) && nodeVar110 ) ) {

		let nodeConst66 = ( ( nodeVar79 + nodeVar109 ) - ( nodeVar89 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst66 * nodeConst66 ), 1.0 ) );
		

	}

	let nodeConst67 = clamp( ( nodeConst0 + vec2<i32>( 1, 2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
	nodeVar111 = textureLoad( nodeUniform3, nodeConst67, u32( 0u ) ).xy;
	nodeVar112 = nodeVar111;
	nodeVar113 = textureLoad( nodeUniform0, nodeConst67, u32( 0u ) );
	nodeVar114 = vec2<f32>( dot( nodeVar113.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeVar113.w );
	let nodeConst68 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst67.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst67.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar112.x ) ), floor( ( nodeVar112.y / 256.0 ) ) );
	nodeVar115 = ( ( nodeConst68.w == nodeVar7.w ) && ( abs( ( nodeConst68.z - nodeVar7.z ) ) < ( ( abs( nodeVar7.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar90 && nodeVar65 ) && nodeVar115 ) ) {

		let nodeConst69 = ( ( nodeVar64 + nodeVar114 ) - ( nodeVar89 * vec2<f32>( 2.0 ) ) );
		nodeVar10 = ( nodeVar10 + vec3<f32>( ( nodeConst69 * nodeConst69 ), 1.0 ) );
		

	}

	nodeVar116 = ( nodeVar10.xy / vec2<f32>( max( ( nodeVar10.z * 6.0 ), 0.000001 ) ) );

	if ( ( nodeVar10.z == 0.0 ) ) {

		nodeVar116 = ( nodeVar49 * nodeVar49 );
		

	}

	let nodeConst70 = ( nodeVar116 * vec2<f32>( nodeVar9 ) );
	nodeVar117 = textureLoad( nodeUniform4, nodeConst0, u32( 0u ) );
	nodeVar118 = sqrt( vec2<f32>( mix( nodeConst70.x, nodeVar117.w, clamp( ( ( nodeVar9 - 1.0 ) / 3.0 ), 0.0, 1.0 ) ), nodeConst70.y ) );
	let nodeConst71 = ( nodeVar7.w == 0.0 );

	if ( nodeConst71 ) {

		nodeVar120 = -1.0;

	} else {

		nodeVar120 = nodeVar118.x;

	}


	if ( nodeConst71 ) {

		nodeVar121 = -1.0;

	} else {

		nodeVar121 = nodeVar118.y;

	}

	nodeVar119 = StructType0( vec4<f32>( nodeVar1.xyz, nodeVar120 ), vec4<f32>( nodeVar1.w, nodeVar121, 0.0, 0.0 ) );
	output.m0 = nodeVar119.m0;
	output.m1 = nodeVar119.m1;

	// result

	return output;

}
