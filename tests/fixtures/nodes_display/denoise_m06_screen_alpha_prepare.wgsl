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
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_depth_2d;
@binding( 2 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 3 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : vec2<f32>,
	nodeUniform2 : mat4x4<f32>
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : bool;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : bool;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : bool;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec2<f32>;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : bool;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec2<f32>;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : bool;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : vec2<f32>;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : bool;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : vec4<f32>;
var<private> nodeVar46 : vec2<f32>;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : bool;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : vec4<f32>;
var<private> nodeVar52 : vec2<f32>;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : bool;
var<private> nodeVar55 : f32;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : vec4<f32>;
var<private> nodeVar58 : vec2<f32>;
var<private> nodeVar59 : f32;
var<private> nodeVar60 : bool;
var<private> nodeVar61 : f32;
var<private> nodeVar62 : f32;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : vec2<f32>;
var<private> nodeVar65 : f32;
var<private> nodeVar66 : bool;
var<private> nodeVar67 : f32;
var<private> nodeVar68 : f32;
var<private> nodeVar69 : vec4<f32>;
var<private> nodeVar70 : vec2<f32>;
var<private> nodeVar71 : f32;
var<private> nodeVar72 : bool;
var<private> nodeVar73 : f32;
var<private> nodeVar74 : f32;
var<private> nodeVar75 : vec4<f32>;
var<private> nodeVar76 : vec2<f32>;
var<private> nodeVar77 : f32;
var<private> nodeVar78 : bool;
var<private> nodeVar79 : f32;
var<private> nodeVar80 : f32;
var<private> nodeVar81 : vec4<f32>;
var<private> nodeVar82 : vec2<f32>;
var<private> nodeVar83 : f32;
var<private> nodeVar84 : bool;
var<private> nodeVar85 : f32;
var<private> nodeVar86 : f32;
var<private> nodeVar87 : vec4<f32>;
var<private> nodeVar88 : vec2<f32>;
var<private> nodeVar89 : f32;
var<private> nodeVar90 : bool;
var<private> nodeVar91 : f32;
var<private> nodeVar92 : f32;
var<private> nodeVar93 : vec4<f32>;
var<private> nodeVar94 : vec2<f32>;
var<private> nodeVar95 : f32;
var<private> nodeVar96 : bool;
var<private> nodeVar97 : f32;
var<private> nodeVar98 : f32;
var<private> nodeVar99 : vec4<f32>;
var<private> nodeVar100 : vec2<f32>;
var<private> nodeVar101 : f32;
var<private> nodeVar102 : bool;
var<private> nodeVar103 : f32;
var<private> nodeVar104 : f32;
var<private> nodeVar105 : vec4<f32>;
var<private> nodeVar106 : vec2<f32>;
var<private> nodeVar107 : f32;
var<private> nodeVar108 : bool;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : f32;
var<private> nodeVar111 : vec4<f32>;
var<private> nodeVar112 : vec2<f32>;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : bool;
var<private> nodeVar115 : f32;
var<private> nodeVar116 : f32;
var<private> nodeVar117 : vec4<f32>;
var<private> nodeVar118 : vec2<f32>;
var<private> nodeVar119 : f32;
var<private> nodeVar120 : bool;
var<private> nodeVar121 : f32;
var<private> nodeVar122 : f32;
var<private> nodeVar123 : vec4<f32>;
var<private> nodeVar124 : vec2<f32>;
var<private> nodeVar125 : f32;
var<private> nodeVar126 : bool;
var<private> nodeVar127 : f32;
var<private> nodeVar128 : f32;
var<private> nodeVar129 : vec4<f32>;
var<private> nodeVar130 : vec2<f32>;
var<private> nodeVar131 : f32;
var<private> nodeVar132 : bool;
var<private> nodeVar133 : vec2<f32>;
var<private> nodeVar134 : vec2<f32>;
var<private> nodeVar135 : vec2<f32>;
var<private> nodeVar136 : StructType0;
var<private> nodeVar137 : f32;
var<private> nodeVar138 : f32;
var<private> nodeVar139 : f32;
var<private> nodeVar140 : vec2<f32>;
var<private> nodeVar141 : vec2<i32>;
var<private> nodeVar142 : f32;
var<private> nodeVar143 : f32;
var<private> nodeVar144 : f32;
var<private> nodeVar145 : f32;
var<private> nodeVar146 : f32;
var<private> nodeVar147 : f32;
var<private> nodeVar148 : f32;
var<private> nodeVar149 : f32;
var<private> nodeVar150 : f32;
var<private> nodeVar151 : f32;
var<private> nodeVar152 : f32;
var<private> nodeVar153 : f32;
var<private> nodeVar154 : f32;
var<private> nodeVar155 : f32;
var<private> nodeVar156 : f32;
var<private> nodeVar157 : f32;
var<private> nodeVar158 : f32;
var<private> nodeVar159 : f32;
var<private> nodeVar160 : f32;
var<private> nodeVar161 : f32;
var<private> nodeVar162 : f32;
var<private> nodeVar163 : f32;
var<private> nodeVar164 : vec3<f32>;
var<private> nodeVar165 : vec3<f32>;
var<private> nodeVar166 : vec3<f32>;
var<private> nodeVar167 : f32;
var<private> nodeVar168 : f32;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	let nodeConst0 = vec2<i32>( fragCoord.xy );
	let nodeConst1 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst2 = vec2<i32>( ( ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5 ) ) * nodeConst1 ) / object.nodeUniform1 ) );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst2, u32( 0u ) );
	nodeVar1 = nodeVar0;
	let nodeConst3 = ( ( vec2<f32>( nodeConst2 ) + vec2<f32>( 0.5 ) ) / nodeConst1 );
	let nodeConst4 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst3.x, ( 1.0 - nodeConst3.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar1 ), 1.0 ) );

	if ( ( nodeVar1 >= 1.0 ) ) {

		nodeVar2 = 0.0;

	} else {

		nodeVar2 = 1.0;

	}

	let nodeConst5 = vec4<f32>( ( nodeConst4.xyz / vec3<f32>( nodeConst4.w ) ), nodeVar2 );
	nodeVar3 = nodeConst5;
	nodeVar4 = textureLoad( nodeUniform3, nodeConst0, u32( 0u ) );
	nodeVar5 = nodeVar4;
	nodeVar6 = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst6 = clamp( ( nodeConst0 + vec2<i32>( -1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst7 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst8 = vec2<i32>( ( ( ( vec2<f32>( nodeConst6 ) + vec2<f32>( 0.5 ) ) * nodeConst7 ) / object.nodeUniform1 ) );
	nodeVar7 = textureLoad( nodeUniform0, nodeConst8, u32( 0u ) );
	nodeVar8 = nodeVar7;
	nodeVar9 = textureLoad( nodeUniform3, nodeConst6, u32( 0u ) );
	let nodeConst9 = nodeVar9;
	nodeVar10 = vec2<f32>( dot( nodeConst9.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst9.w );
	let nodeConst10 = ( ( vec2<f32>( nodeConst8 ) + vec2<f32>( 0.5 ) ) / nodeConst7 );
	let nodeConst11 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst10.x, ( 1.0 - nodeConst10.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar8 ), 1.0 ) );

	if ( ( nodeVar8 >= 1.0 ) ) {

		nodeVar11 = 0.0;

	} else {

		nodeVar11 = 1.0;

	}

	let nodeConst12 = vec4<f32>( ( nodeConst11.xyz / vec3<f32>( nodeConst11.w ) ), nodeVar11 );
	nodeVar12 = ( ( nodeConst12.w == nodeVar3.w ) && ( abs( ( nodeConst12.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst13 = clamp( ( nodeConst0 + vec2<i32>( -2, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst14 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst15 = vec2<i32>( ( ( ( vec2<f32>( nodeConst13 ) + vec2<f32>( 0.5 ) ) * nodeConst14 ) / object.nodeUniform1 ) );
	nodeVar13 = textureLoad( nodeUniform0, nodeConst15, u32( 0u ) );
	nodeVar14 = nodeVar13;
	nodeVar15 = textureLoad( nodeUniform3, nodeConst13, u32( 0u ) );
	let nodeConst16 = nodeVar15;
	nodeVar16 = vec2<f32>( dot( nodeConst16.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst16.w );
	let nodeConst17 = ( ( vec2<f32>( nodeConst15 ) + vec2<f32>( 0.5 ) ) / nodeConst14 );
	let nodeConst18 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst17.x, ( 1.0 - nodeConst17.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar14 ), 1.0 ) );

	if ( ( nodeVar14 >= 1.0 ) ) {

		nodeVar17 = 0.0;

	} else {

		nodeVar17 = 1.0;

	}

	let nodeConst19 = vec4<f32>( ( nodeConst18.xyz / vec3<f32>( nodeConst18.w ) ), nodeVar17 );
	nodeVar18 = ( ( nodeConst19.w == nodeVar3.w ) && ( abs( ( nodeConst19.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst20 = clamp( ( nodeConst0 + vec2<i32>( 0, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst21 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst22 = vec2<i32>( ( ( ( vec2<f32>( nodeConst20 ) + vec2<f32>( 0.5 ) ) * nodeConst21 ) / object.nodeUniform1 ) );
	nodeVar19 = textureLoad( nodeUniform0, nodeConst22, u32( 0u ) );
	nodeVar20 = nodeVar19;
	nodeVar21 = textureLoad( nodeUniform3, nodeConst20, u32( 0u ) );
	let nodeConst23 = nodeVar21;
	nodeVar22 = vec2<f32>( dot( nodeConst23.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst23.w );
	let nodeConst24 = ( ( vec2<f32>( nodeConst22 ) + vec2<f32>( 0.5 ) ) / nodeConst21 );
	let nodeConst25 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst24.x, ( 1.0 - nodeConst24.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar20 ), 1.0 ) );

	if ( ( nodeVar20 >= 1.0 ) ) {

		nodeVar23 = 0.0;

	} else {

		nodeVar23 = 1.0;

	}

	let nodeConst26 = vec4<f32>( ( nodeConst25.xyz / vec3<f32>( nodeConst25.w ) ), nodeVar23 );
	nodeVar24 = ( ( nodeConst26.w == nodeVar3.w ) && ( abs( ( nodeConst26.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar12 && nodeVar18 ) && nodeVar24 ) ) {

		let nodeConst27 = ( ( nodeVar16 + nodeVar22 ) - ( nodeVar10 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst27 * nodeConst27 ), 1.0 ) );
		

	}

	let nodeConst28 = clamp( ( nodeConst0 + vec2<i32>( -1, -2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst29 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst30 = vec2<i32>( ( ( ( vec2<f32>( nodeConst28 ) + vec2<f32>( 0.5 ) ) * nodeConst29 ) / object.nodeUniform1 ) );
	nodeVar25 = textureLoad( nodeUniform0, nodeConst30, u32( 0u ) );
	nodeVar26 = nodeVar25;
	nodeVar27 = textureLoad( nodeUniform3, nodeConst28, u32( 0u ) );
	let nodeConst31 = nodeVar27;
	nodeVar28 = vec2<f32>( dot( nodeConst31.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst31.w );
	let nodeConst32 = ( ( vec2<f32>( nodeConst30 ) + vec2<f32>( 0.5 ) ) / nodeConst29 );
	let nodeConst33 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst32.x, ( 1.0 - nodeConst32.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar26 ), 1.0 ) );

	if ( ( nodeVar26 >= 1.0 ) ) {

		nodeVar29 = 0.0;

	} else {

		nodeVar29 = 1.0;

	}

	let nodeConst34 = vec4<f32>( ( nodeConst33.xyz / vec3<f32>( nodeConst33.w ) ), nodeVar29 );
	nodeVar30 = ( ( nodeConst34.w == nodeVar3.w ) && ( abs( ( nodeConst34.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst35 = clamp( ( nodeConst0 + vec2<i32>( -1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst36 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst37 = vec2<i32>( ( ( ( vec2<f32>( nodeConst35 ) + vec2<f32>( 0.5 ) ) * nodeConst36 ) / object.nodeUniform1 ) );
	nodeVar31 = textureLoad( nodeUniform0, nodeConst37, u32( 0u ) );
	nodeVar32 = nodeVar31;
	nodeVar33 = textureLoad( nodeUniform3, nodeConst35, u32( 0u ) );
	let nodeConst38 = nodeVar33;
	nodeVar34 = vec2<f32>( dot( nodeConst38.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst38.w );
	let nodeConst39 = ( ( vec2<f32>( nodeConst37 ) + vec2<f32>( 0.5 ) ) / nodeConst36 );
	let nodeConst40 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst39.x, ( 1.0 - nodeConst39.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar32 ), 1.0 ) );

	if ( ( nodeVar32 >= 1.0 ) ) {

		nodeVar35 = 0.0;

	} else {

		nodeVar35 = 1.0;

	}

	let nodeConst41 = vec4<f32>( ( nodeConst40.xyz / vec3<f32>( nodeConst40.w ) ), nodeVar35 );
	nodeVar36 = ( ( nodeConst41.w == nodeVar3.w ) && ( abs( ( nodeConst41.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar12 && nodeVar30 ) && nodeVar36 ) ) {

		let nodeConst42 = ( ( nodeVar28 + nodeVar34 ) - ( nodeVar10 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst42 * nodeConst42 ), 1.0 ) );
		

	}

	let nodeConst43 = clamp( ( nodeConst0 + vec2<i32>( 1, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst44 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst45 = vec2<i32>( ( ( ( vec2<f32>( nodeConst43 ) + vec2<f32>( 0.5 ) ) * nodeConst44 ) / object.nodeUniform1 ) );
	nodeVar37 = textureLoad( nodeUniform0, nodeConst45, u32( 0u ) );
	nodeVar38 = nodeVar37;
	nodeVar39 = textureLoad( nodeUniform3, nodeConst43, u32( 0u ) );
	let nodeConst46 = nodeVar39;
	nodeVar40 = vec2<f32>( dot( nodeConst46.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst46.w );
	let nodeConst47 = ( ( vec2<f32>( nodeConst45 ) + vec2<f32>( 0.5 ) ) / nodeConst44 );
	let nodeConst48 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst47.x, ( 1.0 - nodeConst47.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar38 ), 1.0 ) );

	if ( ( nodeVar38 >= 1.0 ) ) {

		nodeVar41 = 0.0;

	} else {

		nodeVar41 = 1.0;

	}

	let nodeConst49 = vec4<f32>( ( nodeConst48.xyz / vec3<f32>( nodeConst48.w ) ), nodeVar41 );
	nodeVar42 = ( ( nodeConst49.w == nodeVar3.w ) && ( abs( ( nodeConst49.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar24 && nodeVar12 ) && nodeVar42 ) ) {

		let nodeConst50 = ( ( nodeVar10 + nodeVar40 ) - ( nodeVar22 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst50 * nodeConst50 ), 1.0 ) );
		

	}

	let nodeConst51 = clamp( ( nodeConst0 + vec2<i32>( 0, -2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst52 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst53 = vec2<i32>( ( ( ( vec2<f32>( nodeConst51 ) + vec2<f32>( 0.5 ) ) * nodeConst52 ) / object.nodeUniform1 ) );
	nodeVar43 = textureLoad( nodeUniform0, nodeConst53, u32( 0u ) );
	nodeVar44 = nodeVar43;
	nodeVar45 = textureLoad( nodeUniform3, nodeConst51, u32( 0u ) );
	let nodeConst54 = nodeVar45;
	nodeVar46 = vec2<f32>( dot( nodeConst54.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst54.w );
	let nodeConst55 = ( ( vec2<f32>( nodeConst53 ) + vec2<f32>( 0.5 ) ) / nodeConst52 );
	let nodeConst56 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst55.x, ( 1.0 - nodeConst55.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar44 ), 1.0 ) );

	if ( ( nodeVar44 >= 1.0 ) ) {

		nodeVar47 = 0.0;

	} else {

		nodeVar47 = 1.0;

	}

	let nodeConst57 = vec4<f32>( ( nodeConst56.xyz / vec3<f32>( nodeConst56.w ) ), nodeVar47 );
	nodeVar48 = ( ( nodeConst57.w == nodeVar3.w ) && ( abs( ( nodeConst57.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst58 = clamp( ( nodeConst0 + vec2<i32>( 0, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst59 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst60 = vec2<i32>( ( ( ( vec2<f32>( nodeConst58 ) + vec2<f32>( 0.5 ) ) * nodeConst59 ) / object.nodeUniform1 ) );
	nodeVar49 = textureLoad( nodeUniform0, nodeConst60, u32( 0u ) );
	nodeVar50 = nodeVar49;
	nodeVar51 = textureLoad( nodeUniform3, nodeConst58, u32( 0u ) );
	let nodeConst61 = nodeVar51;
	nodeVar52 = vec2<f32>( dot( nodeConst61.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst61.w );
	let nodeConst62 = ( ( vec2<f32>( nodeConst60 ) + vec2<f32>( 0.5 ) ) / nodeConst59 );
	let nodeConst63 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst62.x, ( 1.0 - nodeConst62.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar50 ), 1.0 ) );

	if ( ( nodeVar50 >= 1.0 ) ) {

		nodeVar53 = 0.0;

	} else {

		nodeVar53 = 1.0;

	}

	let nodeConst64 = vec4<f32>( ( nodeConst63.xyz / vec3<f32>( nodeConst63.w ) ), nodeVar53 );
	nodeVar54 = ( ( nodeConst64.w == nodeVar3.w ) && ( abs( ( nodeConst64.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar24 && nodeVar48 ) && nodeVar54 ) ) {

		let nodeConst65 = ( ( nodeVar46 + nodeVar52 ) - ( nodeVar22 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst65 * nodeConst65 ), 1.0 ) );
		

	}

	let nodeConst66 = clamp( ( nodeConst0 + vec2<i32>( 2, -1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst67 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst68 = vec2<i32>( ( ( ( vec2<f32>( nodeConst66 ) + vec2<f32>( 0.5 ) ) * nodeConst67 ) / object.nodeUniform1 ) );
	nodeVar55 = textureLoad( nodeUniform0, nodeConst68, u32( 0u ) );
	nodeVar56 = nodeVar55;
	nodeVar57 = textureLoad( nodeUniform3, nodeConst66, u32( 0u ) );
	let nodeConst69 = nodeVar57;
	nodeVar58 = vec2<f32>( dot( nodeConst69.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst69.w );
	let nodeConst70 = ( ( vec2<f32>( nodeConst68 ) + vec2<f32>( 0.5 ) ) / nodeConst67 );
	let nodeConst71 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst70.x, ( 1.0 - nodeConst70.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar56 ), 1.0 ) );

	if ( ( nodeVar56 >= 1.0 ) ) {

		nodeVar59 = 0.0;

	} else {

		nodeVar59 = 1.0;

	}

	let nodeConst72 = vec4<f32>( ( nodeConst71.xyz / vec3<f32>( nodeConst71.w ) ), nodeVar59 );
	nodeVar60 = ( ( nodeConst72.w == nodeVar3.w ) && ( abs( ( nodeConst72.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar42 && nodeVar24 ) && nodeVar60 ) ) {

		let nodeConst73 = ( ( nodeVar22 + nodeVar58 ) - ( nodeVar40 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst73 * nodeConst73 ), 1.0 ) );
		

	}

	let nodeConst74 = clamp( ( nodeConst0 + vec2<i32>( 1, -2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst75 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst76 = vec2<i32>( ( ( ( vec2<f32>( nodeConst74 ) + vec2<f32>( 0.5 ) ) * nodeConst75 ) / object.nodeUniform1 ) );
	nodeVar61 = textureLoad( nodeUniform0, nodeConst76, u32( 0u ) );
	nodeVar62 = nodeVar61;
	nodeVar63 = textureLoad( nodeUniform3, nodeConst74, u32( 0u ) );
	let nodeConst77 = nodeVar63;
	nodeVar64 = vec2<f32>( dot( nodeConst77.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst77.w );
	let nodeConst78 = ( ( vec2<f32>( nodeConst76 ) + vec2<f32>( 0.5 ) ) / nodeConst75 );
	let nodeConst79 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst78.x, ( 1.0 - nodeConst78.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar62 ), 1.0 ) );

	if ( ( nodeVar62 >= 1.0 ) ) {

		nodeVar65 = 0.0;

	} else {

		nodeVar65 = 1.0;

	}

	let nodeConst80 = vec4<f32>( ( nodeConst79.xyz / vec3<f32>( nodeConst79.w ) ), nodeVar65 );
	nodeVar66 = ( ( nodeConst80.w == nodeVar3.w ) && ( abs( ( nodeConst80.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );
	let nodeConst81 = clamp( ( nodeConst0 + vec2<i32>( 1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst82 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst83 = vec2<i32>( ( ( ( vec2<f32>( nodeConst81 ) + vec2<f32>( 0.5 ) ) * nodeConst82 ) / object.nodeUniform1 ) );
	nodeVar67 = textureLoad( nodeUniform0, nodeConst83, u32( 0u ) );
	nodeVar68 = nodeVar67;
	nodeVar69 = textureLoad( nodeUniform3, nodeConst81, u32( 0u ) );
	let nodeConst84 = nodeVar69;
	nodeVar70 = vec2<f32>( dot( nodeConst84.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst84.w );
	let nodeConst85 = ( ( vec2<f32>( nodeConst83 ) + vec2<f32>( 0.5 ) ) / nodeConst82 );
	let nodeConst86 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst85.x, ( 1.0 - nodeConst85.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar68 ), 1.0 ) );

	if ( ( nodeVar68 >= 1.0 ) ) {

		nodeVar71 = 0.0;

	} else {

		nodeVar71 = 1.0;

	}

	let nodeConst87 = vec4<f32>( ( nodeConst86.xyz / vec3<f32>( nodeConst86.w ) ), nodeVar71 );
	nodeVar72 = ( ( nodeConst87.w == nodeVar3.w ) && ( abs( ( nodeConst87.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar42 && nodeVar66 ) && nodeVar72 ) ) {

		let nodeConst88 = ( ( nodeVar64 + nodeVar70 ) - ( nodeVar40 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst88 * nodeConst88 ), 1.0 ) );
		

	}

	let nodeConst89 = clamp( ( nodeConst0 + vec2<i32>( -2, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst90 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst91 = vec2<i32>( ( ( ( vec2<f32>( nodeConst89 ) + vec2<f32>( 0.5 ) ) * nodeConst90 ) / object.nodeUniform1 ) );
	nodeVar73 = textureLoad( nodeUniform0, nodeConst91, u32( 0u ) );
	nodeVar74 = nodeVar73;
	nodeVar75 = textureLoad( nodeUniform3, nodeConst89, u32( 0u ) );
	let nodeConst92 = nodeVar75;
	nodeVar76 = vec2<f32>( dot( nodeConst92.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst92.w );
	let nodeConst93 = ( ( vec2<f32>( nodeConst91 ) + vec2<f32>( 0.5 ) ) / nodeConst90 );
	let nodeConst94 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst93.x, ( 1.0 - nodeConst93.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar74 ), 1.0 ) );

	if ( ( nodeVar74 >= 1.0 ) ) {

		nodeVar77 = 0.0;

	} else {

		nodeVar77 = 1.0;

	}

	let nodeConst95 = vec4<f32>( ( nodeConst94.xyz / vec3<f32>( nodeConst94.w ) ), nodeVar77 );
	nodeVar78 = ( ( nodeConst95.w == nodeVar3.w ) && ( abs( ( nodeConst95.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar36 && nodeVar78 ) && nodeVar54 ) ) {

		let nodeConst96 = ( ( nodeVar76 + nodeVar52 ) - ( nodeVar34 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst96 * nodeConst96 ), 1.0 ) );
		

	}

	let nodeConst97 = clamp( ( nodeConst0 + vec2<i32>( -1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst98 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst99 = vec2<i32>( ( ( ( vec2<f32>( nodeConst97 ) + vec2<f32>( 0.5 ) ) * nodeConst98 ) / object.nodeUniform1 ) );
	nodeVar79 = textureLoad( nodeUniform0, nodeConst99, u32( 0u ) );
	nodeVar80 = nodeVar79;
	nodeVar81 = textureLoad( nodeUniform3, nodeConst97, u32( 0u ) );
	let nodeConst100 = nodeVar81;
	nodeVar82 = vec2<f32>( dot( nodeConst100.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst100.w );
	let nodeConst101 = ( ( vec2<f32>( nodeConst99 ) + vec2<f32>( 0.5 ) ) / nodeConst98 );
	let nodeConst102 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst101.x, ( 1.0 - nodeConst101.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar80 ), 1.0 ) );

	if ( ( nodeVar80 >= 1.0 ) ) {

		nodeVar83 = 0.0;

	} else {

		nodeVar83 = 1.0;

	}

	let nodeConst103 = vec4<f32>( ( nodeConst102.xyz / vec3<f32>( nodeConst102.w ) ), nodeVar83 );
	nodeVar84 = ( ( nodeConst103.w == nodeVar3.w ) && ( abs( ( nodeConst103.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar36 && nodeVar12 ) && nodeVar84 ) ) {

		let nodeConst104 = ( ( nodeVar10 + nodeVar82 ) - ( nodeVar34 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst104 * nodeConst104 ), 1.0 ) );
		

	}


	if ( ( ( nodeVar54 && nodeVar36 ) && nodeVar72 ) ) {

		let nodeConst105 = ( ( nodeVar34 + nodeVar70 ) - ( nodeVar52 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst105 * nodeConst105 ), 1.0 ) );
		

	}

	let nodeConst106 = clamp( ( nodeConst0 + vec2<i32>( 0, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst107 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst108 = vec2<i32>( ( ( ( vec2<f32>( nodeConst106 ) + vec2<f32>( 0.5 ) ) * nodeConst107 ) / object.nodeUniform1 ) );
	nodeVar85 = textureLoad( nodeUniform0, nodeConst108, u32( 0u ) );
	nodeVar86 = nodeVar85;
	nodeVar87 = textureLoad( nodeUniform3, nodeConst106, u32( 0u ) );
	let nodeConst109 = nodeVar87;
	nodeVar88 = vec2<f32>( dot( nodeConst109.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst109.w );
	let nodeConst110 = ( ( vec2<f32>( nodeConst108 ) + vec2<f32>( 0.5 ) ) / nodeConst107 );
	let nodeConst111 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst110.x, ( 1.0 - nodeConst110.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar86 ), 1.0 ) );

	if ( ( nodeVar86 >= 1.0 ) ) {

		nodeVar89 = 0.0;

	} else {

		nodeVar89 = 1.0;

	}

	let nodeConst112 = vec4<f32>( ( nodeConst111.xyz / vec3<f32>( nodeConst111.w ) ), nodeVar89 );
	nodeVar90 = ( ( nodeConst112.w == nodeVar3.w ) && ( abs( ( nodeConst112.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar54 && nodeVar24 ) && nodeVar90 ) ) {

		let nodeConst113 = ( ( nodeVar22 + nodeVar88 ) - ( nodeVar52 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst113 * nodeConst113 ), 1.0 ) );
		

	}

	let nodeConst114 = clamp( ( nodeConst0 + vec2<i32>( 2, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst115 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst116 = vec2<i32>( ( ( ( vec2<f32>( nodeConst114 ) + vec2<f32>( 0.5 ) ) * nodeConst115 ) / object.nodeUniform1 ) );
	nodeVar91 = textureLoad( nodeUniform0, nodeConst116, u32( 0u ) );
	nodeVar92 = nodeVar91;
	nodeVar93 = textureLoad( nodeUniform3, nodeConst114, u32( 0u ) );
	let nodeConst117 = nodeVar93;
	nodeVar94 = vec2<f32>( dot( nodeConst117.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst117.w );
	let nodeConst118 = ( ( vec2<f32>( nodeConst116 ) + vec2<f32>( 0.5 ) ) / nodeConst115 );
	let nodeConst119 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst118.x, ( 1.0 - nodeConst118.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar92 ), 1.0 ) );

	if ( ( nodeVar92 >= 1.0 ) ) {

		nodeVar95 = 0.0;

	} else {

		nodeVar95 = 1.0;

	}

	let nodeConst120 = vec4<f32>( ( nodeConst119.xyz / vec3<f32>( nodeConst119.w ) ), nodeVar95 );
	nodeVar96 = ( ( nodeConst120.w == nodeVar3.w ) && ( abs( ( nodeConst120.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar72 && nodeVar54 ) && nodeVar96 ) ) {

		let nodeConst121 = ( ( nodeVar52 + nodeVar94 ) - ( nodeVar70 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst121 * nodeConst121 ), 1.0 ) );
		

	}

	let nodeConst122 = clamp( ( nodeConst0 + vec2<i32>( 1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst123 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst124 = vec2<i32>( ( ( ( vec2<f32>( nodeConst122 ) + vec2<f32>( 0.5 ) ) * nodeConst123 ) / object.nodeUniform1 ) );
	nodeVar97 = textureLoad( nodeUniform0, nodeConst124, u32( 0u ) );
	nodeVar98 = nodeVar97;
	nodeVar99 = textureLoad( nodeUniform3, nodeConst122, u32( 0u ) );
	let nodeConst125 = nodeVar99;
	nodeVar100 = vec2<f32>( dot( nodeConst125.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst125.w );
	let nodeConst126 = ( ( vec2<f32>( nodeConst124 ) + vec2<f32>( 0.5 ) ) / nodeConst123 );
	let nodeConst127 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst126.x, ( 1.0 - nodeConst126.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar98 ), 1.0 ) );

	if ( ( nodeVar98 >= 1.0 ) ) {

		nodeVar101 = 0.0;

	} else {

		nodeVar101 = 1.0;

	}

	let nodeConst128 = vec4<f32>( ( nodeConst127.xyz / vec3<f32>( nodeConst127.w ) ), nodeVar101 );
	nodeVar102 = ( ( nodeConst128.w == nodeVar3.w ) && ( abs( ( nodeConst128.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar72 && nodeVar42 ) && nodeVar102 ) ) {

		let nodeConst129 = ( ( nodeVar40 + nodeVar100 ) - ( nodeVar70 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst129 * nodeConst129 ), 1.0 ) );
		

	}

	let nodeConst130 = clamp( ( nodeConst0 + vec2<i32>( -2, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst131 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst132 = vec2<i32>( ( ( ( vec2<f32>( nodeConst130 ) + vec2<f32>( 0.5 ) ) * nodeConst131 ) / object.nodeUniform1 ) );
	nodeVar103 = textureLoad( nodeUniform0, nodeConst132, u32( 0u ) );
	nodeVar104 = nodeVar103;
	nodeVar105 = textureLoad( nodeUniform3, nodeConst130, u32( 0u ) );
	let nodeConst133 = nodeVar105;
	nodeVar106 = vec2<f32>( dot( nodeConst133.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst133.w );
	let nodeConst134 = ( ( vec2<f32>( nodeConst132 ) + vec2<f32>( 0.5 ) ) / nodeConst131 );
	let nodeConst135 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst134.x, ( 1.0 - nodeConst134.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar104 ), 1.0 ) );

	if ( ( nodeVar104 >= 1.0 ) ) {

		nodeVar107 = 0.0;

	} else {

		nodeVar107 = 1.0;

	}

	let nodeConst136 = vec4<f32>( ( nodeConst135.xyz / vec3<f32>( nodeConst135.w ) ), nodeVar107 );
	nodeVar108 = ( ( nodeConst136.w == nodeVar3.w ) && ( abs( ( nodeConst136.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar84 && nodeVar108 ) && nodeVar90 ) ) {

		let nodeConst137 = ( ( nodeVar106 + nodeVar88 ) - ( nodeVar82 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst137 * nodeConst137 ), 1.0 ) );
		

	}

	let nodeConst138 = clamp( ( nodeConst0 + vec2<i32>( -1, 2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst139 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst140 = vec2<i32>( ( ( ( vec2<f32>( nodeConst138 ) + vec2<f32>( 0.5 ) ) * nodeConst139 ) / object.nodeUniform1 ) );
	nodeVar109 = textureLoad( nodeUniform0, nodeConst140, u32( 0u ) );
	nodeVar110 = nodeVar109;
	nodeVar111 = textureLoad( nodeUniform3, nodeConst138, u32( 0u ) );
	let nodeConst141 = nodeVar111;
	nodeVar112 = vec2<f32>( dot( nodeConst141.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst141.w );
	let nodeConst142 = ( ( vec2<f32>( nodeConst140 ) + vec2<f32>( 0.5 ) ) / nodeConst139 );
	let nodeConst143 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst142.x, ( 1.0 - nodeConst142.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar110 ), 1.0 ) );

	if ( ( nodeVar110 >= 1.0 ) ) {

		nodeVar113 = 0.0;

	} else {

		nodeVar113 = 1.0;

	}

	let nodeConst144 = vec4<f32>( ( nodeConst143.xyz / vec3<f32>( nodeConst143.w ) ), nodeVar113 );
	nodeVar114 = ( ( nodeConst144.w == nodeVar3.w ) && ( abs( ( nodeConst144.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar84 && nodeVar36 ) && nodeVar114 ) ) {

		let nodeConst145 = ( ( nodeVar34 + nodeVar112 ) - ( nodeVar82 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst145 * nodeConst145 ), 1.0 ) );
		

	}


	if ( ( ( nodeVar90 && nodeVar84 ) && nodeVar102 ) ) {

		let nodeConst146 = ( ( nodeVar82 + nodeVar100 ) - ( nodeVar88 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst146 * nodeConst146 ), 1.0 ) );
		

	}

	let nodeConst147 = clamp( ( nodeConst0 + vec2<i32>( 0, 2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst148 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst149 = vec2<i32>( ( ( ( vec2<f32>( nodeConst147 ) + vec2<f32>( 0.5 ) ) * nodeConst148 ) / object.nodeUniform1 ) );
	nodeVar115 = textureLoad( nodeUniform0, nodeConst149, u32( 0u ) );
	nodeVar116 = nodeVar115;
	nodeVar117 = textureLoad( nodeUniform3, nodeConst147, u32( 0u ) );
	let nodeConst150 = nodeVar117;
	nodeVar118 = vec2<f32>( dot( nodeConst150.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst150.w );
	let nodeConst151 = ( ( vec2<f32>( nodeConst149 ) + vec2<f32>( 0.5 ) ) / nodeConst148 );
	let nodeConst152 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst151.x, ( 1.0 - nodeConst151.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar116 ), 1.0 ) );

	if ( ( nodeVar116 >= 1.0 ) ) {

		nodeVar119 = 0.0;

	} else {

		nodeVar119 = 1.0;

	}

	let nodeConst153 = vec4<f32>( ( nodeConst152.xyz / vec3<f32>( nodeConst152.w ) ), nodeVar119 );
	nodeVar120 = ( ( nodeConst153.w == nodeVar3.w ) && ( abs( ( nodeConst153.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar90 && nodeVar54 ) && nodeVar120 ) ) {

		let nodeConst154 = ( ( nodeVar52 + nodeVar118 ) - ( nodeVar88 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst154 * nodeConst154 ), 1.0 ) );
		

	}

	let nodeConst155 = clamp( ( nodeConst0 + vec2<i32>( 2, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst156 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst157 = vec2<i32>( ( ( ( vec2<f32>( nodeConst155 ) + vec2<f32>( 0.5 ) ) * nodeConst156 ) / object.nodeUniform1 ) );
	nodeVar121 = textureLoad( nodeUniform0, nodeConst157, u32( 0u ) );
	nodeVar122 = nodeVar121;
	nodeVar123 = textureLoad( nodeUniform3, nodeConst155, u32( 0u ) );
	let nodeConst158 = nodeVar123;
	nodeVar124 = vec2<f32>( dot( nodeConst158.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst158.w );
	let nodeConst159 = ( ( vec2<f32>( nodeConst157 ) + vec2<f32>( 0.5 ) ) / nodeConst156 );
	let nodeConst160 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst159.x, ( 1.0 - nodeConst159.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar122 ), 1.0 ) );

	if ( ( nodeVar122 >= 1.0 ) ) {

		nodeVar125 = 0.0;

	} else {

		nodeVar125 = 1.0;

	}

	let nodeConst161 = vec4<f32>( ( nodeConst160.xyz / vec3<f32>( nodeConst160.w ) ), nodeVar125 );
	nodeVar126 = ( ( nodeConst161.w == nodeVar3.w ) && ( abs( ( nodeConst161.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar102 && nodeVar90 ) && nodeVar126 ) ) {

		let nodeConst162 = ( ( nodeVar88 + nodeVar124 ) - ( nodeVar100 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst162 * nodeConst162 ), 1.0 ) );
		

	}

	let nodeConst163 = clamp( ( nodeConst0 + vec2<i32>( 1, 2 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform1 ) - vec2<i32>( i32( 1.0 ) ) ) );
	let nodeConst164 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst165 = vec2<i32>( ( ( ( vec2<f32>( nodeConst163 ) + vec2<f32>( 0.5 ) ) * nodeConst164 ) / object.nodeUniform1 ) );
	nodeVar127 = textureLoad( nodeUniform0, nodeConst165, u32( 0u ) );
	nodeVar128 = nodeVar127;
	nodeVar129 = textureLoad( nodeUniform3, nodeConst163, u32( 0u ) );
	let nodeConst166 = nodeVar129;
	nodeVar130 = vec2<f32>( dot( nodeConst166.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), nodeConst166.w );
	let nodeConst167 = ( ( vec2<f32>( nodeConst165 ) + vec2<f32>( 0.5 ) ) / nodeConst164 );
	let nodeConst168 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst167.x, ( 1.0 - nodeConst167.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar128 ), 1.0 ) );

	if ( ( nodeVar128 >= 1.0 ) ) {

		nodeVar131 = 0.0;

	} else {

		nodeVar131 = 1.0;

	}

	let nodeConst169 = vec4<f32>( ( nodeConst168.xyz / vec3<f32>( nodeConst168.w ) ), nodeVar131 );
	nodeVar132 = ( ( nodeConst169.w == nodeVar3.w ) && ( abs( ( nodeConst169.z - nodeVar3.z ) ) < ( ( abs( nodeVar3.z ) * 0.05 ) + 0.000001 ) ) );

	if ( ( ( nodeVar102 && nodeVar72 ) && nodeVar132 ) ) {

		let nodeConst170 = ( ( nodeVar70 + nodeVar130 ) - ( nodeVar100 * vec2<f32>( 2.0 ) ) );
		nodeVar6 = ( nodeVar6 + vec3<f32>( ( nodeConst170 * nodeConst170 ), 1.0 ) );
		

	}

	nodeVar133 = ( nodeVar6.xy / vec2<f32>( max( ( nodeVar6.z * 6.0 ), 0.000001 ) ) );

	if ( ( nodeVar6.z == 0.0 ) ) {

		nodeVar133 = ( nodeVar52 * nodeVar52 );
		

	}

	nodeVar134 = nodeVar133;
	nodeVar135 = sqrt( nodeVar134 );
	let nodeConst171 = ( nodeVar3.w == 0.0 );

	if ( nodeConst171 ) {

		nodeVar137 = -1.0;

	} else {

		nodeVar137 = nodeVar135.x;

	}


	if ( nodeConst171 ) {

		nodeVar138 = -1.0;

	} else {

		nodeVar138 = nodeVar135.y;

	}


	if ( ( nodeConst5.w > 0.0 ) ) {

		nodeVar139 = nodeConst5.z;

	} else {

		nodeVar139 = 0.0;

	}

	nodeVar141 = vec2<i32>( ( nodeConst3 * vec2<f32>( textureDimensions( nodeUniform0, 0 ) ) ) );
	nodeVar142 = textureLoad( nodeUniform0, nodeVar141, u32( 0u ) );
	nodeVar143 = nodeVar142;
	nodeVar144 = textureLoad( nodeUniform0, ( nodeVar141 - vec2<i32>( 2, 0 ) ), u32( 0u ) );
	nodeVar145 = nodeVar144;
	nodeVar146 = textureLoad( nodeUniform0, ( nodeVar141 - vec2<i32>( 1, 0 ) ), u32( 0u ) );
	nodeVar147 = nodeVar146;
	nodeVar148 = textureLoad( nodeUniform0, ( nodeVar141 + vec2<i32>( 1, 0 ) ), u32( 0u ) );
	nodeVar149 = nodeVar148;
	nodeVar150 = textureLoad( nodeUniform0, ( nodeVar141 + vec2<i32>( 2, 0 ) ), u32( 0u ) );
	nodeVar151 = nodeVar150;
	nodeVar152 = textureLoad( nodeUniform0, ( nodeVar141 + vec2<i32>( 0, 2 ) ), u32( 0u ) );
	nodeVar153 = nodeVar152;
	nodeVar154 = textureLoad( nodeUniform0, ( nodeVar141 + vec2<i32>( 0, 1 ) ), u32( 0u ) );
	nodeVar155 = nodeVar154;
	nodeVar156 = textureLoad( nodeUniform0, ( nodeVar141 - vec2<i32>( 0, 1 ) ), u32( 0u ) );
	nodeVar157 = nodeVar156;
	nodeVar158 = textureLoad( nodeUniform0, ( nodeVar141 - vec2<i32>( 0, 2 ) ), u32( 0u ) );
	nodeVar159 = nodeVar158;
	nodeVar160 = abs( ( ( ( 2.0 * nodeVar147 ) - nodeVar145 ) - nodeVar143 ) );
	nodeVar161 = abs( ( ( ( 2.0 * nodeVar149 ) - nodeVar151 ) - nodeVar143 ) );
	nodeVar162 = abs( ( ( ( 2.0 * nodeVar155 ) - nodeVar153 ) - nodeVar143 ) );
	nodeVar163 = abs( ( ( ( 2.0 * nodeVar157 ) - nodeVar159 ) - nodeVar143 ) );
	let nodeConst172 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst3.x, ( 1.0 - nodeConst3.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar143 ), 1.0 ) );
	nodeVar164 = ( nodeConst172.xyz / vec3<f32>( nodeConst172.w ) );

	if ( ( nodeVar160 < nodeVar161 ) ) {

		let nodeConst173 = ( nodeConst3 - vec2<f32>( ( 1.0 / f32( textureDimensions( nodeUniform0, 0 ).x ) ), 0.0 ) );
		let nodeConst174 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst173.x, ( 1.0 - nodeConst173.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar147 ), 1.0 ) );
		nodeVar165 = ( nodeVar164 - ( nodeConst174.xyz / vec3<f32>( nodeConst174.w ) ) );

	} else {

		let nodeConst175 = ( nodeConst3 + vec2<f32>( ( 1.0 / f32( textureDimensions( nodeUniform0, 0 ).x ) ), 0.0 ) );
		let nodeConst176 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst175.x, ( 1.0 - nodeConst175.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar149 ), 1.0 ) );
		nodeVar165 = ( ( - nodeVar164 ) + ( nodeConst176.xyz / vec3<f32>( nodeConst176.w ) ) );

	}


	if ( ( nodeVar162 < nodeVar163 ) ) {

		let nodeConst177 = ( nodeConst3 + vec2<f32>( 0.0, ( 1.0 / f32( textureDimensions( nodeUniform0, 0 ).y ) ) ) );
		let nodeConst178 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst177.x, ( 1.0 - nodeConst177.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar155 ), 1.0 ) );
		nodeVar166 = ( nodeVar164 - ( nodeConst178.xyz / vec3<f32>( nodeConst178.w ) ) );

	} else {

		let nodeConst179 = ( nodeConst3 - vec2<f32>( 0.0, ( 1.0 / f32( textureDimensions( nodeUniform0, 0 ).y ) ) ) );
		let nodeConst180 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst179.x, ( 1.0 - nodeConst179.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar157 ), 1.0 ) );
		nodeVar166 = ( ( - nodeVar164 ) + ( nodeConst180.xyz / vec3<f32>( nodeConst180.w ) ) );

	}

	let nodeConst181 = vec4<f32>( normalize( cross( nodeVar165, nodeVar166 ) ), 1.0 );

	if ( ( nodeConst181.xyz.z < 0.0 ) ) {

		let nodeConst182 = ( nodeConst181.xyz.xy / vec2<f32>( ( ( abs( nodeConst181.xyz.x ) + abs( nodeConst181.xyz.y ) ) + abs( nodeConst181.xyz.z ) ) ) );

		if ( ( nodeConst182.x >= 0.0 ) ) {

			nodeVar167 = 1.0;

		} else {

			nodeVar167 = -1.0;

		}


		if ( ( nodeConst182.y >= 0.0 ) ) {

			nodeVar168 = 1.0;

		} else {

			nodeVar168 = -1.0;

		}

		nodeVar140 = ( ( vec2<f32>( 1.0 ) - abs( nodeConst182.yx ) ) * vec2<f32>( nodeVar167, nodeVar168 ) );

	} else {

		let nodeConst182 = ( nodeConst181.xyz.xy / vec2<f32>( ( ( abs( nodeConst181.xyz.x ) + abs( nodeConst181.xyz.y ) ) + abs( nodeConst181.xyz.z ) ) ) );
		nodeVar140 = nodeConst182;

	}

	nodeVar136 = StructType0( vec4<f32>( nodeVar5.xyz, nodeVar137 ), vec4<f32>( nodeVar5.w, nodeVar138, 0.0, 0.0 ), vec4<f32>( nodeVar139, ( ( nodeConst5.w * 256.0 ) + 0.0 ), 0.0, 0.0 ), vec4<f32>( nodeVar140, nodeConst181.w, 1.0 ) );
	output.m0 = nodeVar136.m0;
	output.m1 = nodeVar136.m1;
	output.m2 = nodeVar136.m2;
	output.m3 = nodeVar136.m3;

	// result

	return output;

}
