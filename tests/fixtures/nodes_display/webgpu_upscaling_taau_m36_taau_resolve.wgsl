// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct StructType0 {
	closestDepth : f32,
	closestPositionTexel : vec2<f32>,
	farthestDepth : f32
};

struct OutputStruct {
	@location( 0 ) color: vec4<f32>
};
var<private> output : OutputStruct;

// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;
@binding( 2 ) @group( 0 ) var nodeUniform1 : texture_depth_2d;
@binding( 3 ) @group( 0 ) var nodeUniform2_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform2 : texture_2d<f32>;
@binding( 6 ) @group( 0 ) var nodeUniform8 : texture_depth_2d;
@binding( 7 ) @group( 0 ) var nodeUniform9_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform9 : texture_2d<f32>;

struct objectStruct {
	nodeUniform3 : vec2<f32>,
	nodeUniform4 : vec2<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : mat4x4<f32>
};
@binding( 5 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : StructType0;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec2<f32>;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : vec2<u32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : f32;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn34 ( color : vec4<f32> ) -> vec4<f32> {

	var nodeVar0 : vec4<f32>;


	nodeVar0 = select( vec4<f32>( 0.0 ), min( color, vec4<f32>( 65504.0 ) ), ( color > vec4<f32>( 0.0 ) ) );


	return nodeVar0;

}


fn fn142 ( currentColor : vec4<f32>, historyColor : vec4<f32>, minColor : vec4<f32>, maxColor : vec4<f32> ) -> vec4<f32> {

	var nodeVar0 : vec4<f32>;

	let nodeConst0 = ( ( maxColor.xyz + minColor.xyz ) * vec3<f32>( 0.5 ) );
	let nodeConst1 = ( ( ( maxColor.xyz - minColor.xyz ) * vec3<f32>( 0.5 ) ) + vec3<f32>( 1e-7 ) );
	let nodeConst2 = ( historyColor - vec4<f32>( nodeConst0, currentColor.w ) );
	let nodeConst3 = ( nodeConst2.xyz / nodeConst1 );
	let nodeConst4 = abs( nodeConst3 );
	let nodeConst5 = max( max( nodeConst4.x, nodeConst4.y ), nodeConst4.z );

	if ( ( nodeConst5 > 1.0 ) ) {

		nodeVar0 = ( vec4<f32>( nodeConst0, currentColor.w ) + ( nodeConst2 / vec4<f32>( nodeConst5 ) ) );

	} else {

		nodeVar0 = historyColor;

	}


	return nodeVar0;

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = 2.0;
	nodeVar1 = vec2<f32>( 0.0, 0.0 );
	nodeVar2 = -1.0;
	let nodeConst0 = ( vec2<f32>( textureDimensions( nodeUniform1, 0 ) ) - vec2<f32>( 1.0 ) );
	let nodeConst1 = vec2<f32>( textureDimensions( nodeUniform2, 0 ) );
	let nodeConst2 = ( nodeVarying0 * nodeConst1 );
	let nodeConst3 = round( ( nodeConst2 - ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) );
	let nodeConst4 = clamp( ( nodeConst3 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar3 = textureLoad( nodeUniform1, vec2<i32>( nodeConst4 ), u32( 0u ) );
	let nodeConst5 = nodeVar3;

	if ( ( nodeConst5 < nodeVar0 ) ) {

		nodeVar0 = nodeConst5;
		nodeVar1 = nodeConst4;
		

	}


	if ( ( nodeConst5 > nodeVar2 ) ) {

		nodeVar2 = nodeConst5;
		

	}

	let nodeConst6 = clamp( ( nodeConst3 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar4 = textureLoad( nodeUniform1, vec2<i32>( nodeConst6 ), u32( 0u ) );
	let nodeConst7 = nodeVar4;

	if ( ( nodeConst7 < nodeVar0 ) ) {

		nodeVar0 = nodeConst7;
		nodeVar1 = nodeConst6;
		

	}


	if ( ( nodeConst7 > nodeVar2 ) ) {

		nodeVar2 = nodeConst7;
		

	}

	let nodeConst8 = clamp( ( nodeConst3 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar5 = textureLoad( nodeUniform1, vec2<i32>( nodeConst8 ), u32( 0u ) );
	let nodeConst9 = nodeVar5;

	if ( ( nodeConst9 < nodeVar0 ) ) {

		nodeVar0 = nodeConst9;
		nodeVar1 = nodeConst8;
		

	}


	if ( ( nodeConst9 > nodeVar2 ) ) {

		nodeVar2 = nodeConst9;
		

	}

	let nodeConst10 = clamp( ( nodeConst3 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar6 = textureLoad( nodeUniform1, vec2<i32>( nodeConst10 ), u32( 0u ) );
	let nodeConst11 = nodeVar6;

	if ( ( nodeConst11 < nodeVar0 ) ) {

		nodeVar0 = nodeConst11;
		nodeVar1 = nodeConst10;
		

	}


	if ( ( nodeConst11 > nodeVar2 ) ) {

		nodeVar2 = nodeConst11;
		

	}

	let nodeConst12 = clamp( ( nodeConst3 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar7 = textureLoad( nodeUniform1, vec2<i32>( nodeConst12 ), u32( 0u ) );
	let nodeConst13 = nodeVar7;

	if ( ( nodeConst13 < nodeVar0 ) ) {

		nodeVar0 = nodeConst13;
		nodeVar1 = nodeConst12;
		

	}


	if ( ( nodeConst13 > nodeVar2 ) ) {

		nodeVar2 = nodeConst13;
		

	}

	let nodeConst14 = clamp( ( nodeConst3 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar8 = textureLoad( nodeUniform1, vec2<i32>( nodeConst14 ), u32( 0u ) );
	let nodeConst15 = nodeVar8;

	if ( ( nodeConst15 < nodeVar0 ) ) {

		nodeVar0 = nodeConst15;
		nodeVar1 = nodeConst14;
		

	}


	if ( ( nodeConst15 > nodeVar2 ) ) {

		nodeVar2 = nodeConst15;
		

	}

	let nodeConst16 = clamp( ( nodeConst3 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar9 = textureLoad( nodeUniform1, vec2<i32>( nodeConst16 ), u32( 0u ) );
	let nodeConst17 = nodeVar9;

	if ( ( nodeConst17 < nodeVar0 ) ) {

		nodeVar0 = nodeConst17;
		nodeVar1 = nodeConst16;
		

	}


	if ( ( nodeConst17 > nodeVar2 ) ) {

		nodeVar2 = nodeConst17;
		

	}

	let nodeConst18 = clamp( ( nodeConst3 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar10 = textureLoad( nodeUniform1, vec2<i32>( nodeConst18 ), u32( 0u ) );
	let nodeConst19 = nodeVar10;

	if ( ( nodeConst19 < nodeVar0 ) ) {

		nodeVar0 = nodeConst19;
		nodeVar1 = nodeConst18;
		

	}


	if ( ( nodeConst19 > nodeVar2 ) ) {

		nodeVar2 = nodeConst19;
		

	}

	let nodeConst20 = clamp( ( nodeConst3 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar11 = textureLoad( nodeUniform1, vec2<i32>( nodeConst20 ), u32( 0u ) );
	let nodeConst21 = nodeVar11;

	if ( ( nodeConst21 < nodeVar0 ) ) {

		nodeVar0 = nodeConst21;
		nodeVar1 = nodeConst20;
		

	}


	if ( ( nodeConst21 > nodeVar2 ) ) {

		nodeVar2 = nodeConst21;
		

	}

	nodeVar12 = StructType0( nodeVar0, nodeVar1, nodeVar2 );
	nodeVar13 = textureLoad( nodeUniform0, vec2<i32>( nodeVar12.closestPositionTexel ), u32( 0u ) ).xy;
	let nodeConst22 = ( nodeVarying0 - ( nodeVar13 * vec2<f32>( 0.5, -0.5 ) ) );
	nodeVar14 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar15 = 0.0;
	nodeVar16 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar17 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	let nodeConst23 = ( all( ( nodeConst22 >= vec2<f32>( 0.0 ) ) ) && all( ( nodeConst22 <= vec2<f32>( 1.0 ) ) ) );
	nodeVar20 = textureDimensions( nodeUniform8, u32( 0 ) );
	nodeVar19 = textureLoad( nodeUniform8, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst22 ) * vec2<f32>( nodeVar20 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar20 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst24 = ( object.nodeUniform7 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst22.x, ( 1.0 - nodeConst22.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar19 ), 1.0 ) );
	let nodeConst25 = ( ( ( object.nodeUniform4.x + ( object.nodeUniform5 * vec4<f32>( ( object.nodeUniform6 * vec4<f32>( ( nodeConst24.xyz / vec3<f32>( nodeConst24.w ) ), 1.0 ) ).xyz, 1.0 ) ).z ) * object.nodeUniform4.y ) / ( ( object.nodeUniform4.y - object.nodeUniform4.x ) * ( object.nodeUniform5 * vec4<f32>( ( object.nodeUniform6 * vec4<f32>( ( nodeConst24.xyz / vec3<f32>( nodeConst24.w ) ), 1.0 ) ).xyz, 1.0 ) ).z ) );
	let nodeConst26 = ( nodeConst23 && ( ( ( nodeVar12.farthestDepth - nodeVar12.closestDepth ) > 0.001 ) || ( ! ( ( nodeVar12.closestDepth - nodeConst25 ) > 0.0005 ) ) ) );

	if ( nodeConst26 ) {

		nodeVar18 = min( ( vec2<f32>( textureDimensions( nodeUniform9, 0 ) ) / nodeConst1 ), vec2<f32>( 1.99 ) );

	} else {

		nodeVar18 = vec2<f32>( 1.0, 1.0 );

	}

	let nodeConst27 = nodeVar18;
	let nodeConst28 = vec2<i32>( nodeConst3 );
	let nodeConst29 = ( nodeConst28 + vec2<i32>( 0, 0 ) );
	nodeVar21 = textureLoad( nodeUniform2, clamp( nodeConst29, vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst30 = fn34( nodeVar21 );
	let nodeConst31 = ( ( nodeConst2 - ( vec2<f32>( nodeConst29 ) + ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) ) * nodeConst27 );
	let nodeConst32 = dot( nodeConst31, nodeConst31 );
	let nodeConst33 = max( ( 1.0 - ( nodeConst32 * 0.25 ) ), 0.0 );
	let nodeConst34 = ( ( ( 1.0 - nodeConst32 ) * ( nodeConst33 * nodeConst33 ) ) * nodeConst33 );
	nodeVar14 = ( nodeVar14 + ( nodeConst30 * vec4<f32>( nodeConst34 ) ) );
	nodeVar15 = ( nodeVar15 + nodeConst34 );
	nodeVar16 = ( nodeVar16 + nodeConst30 );
	nodeVar17 = ( nodeVar17 + ( nodeConst30 * nodeConst30 ) );
	let nodeConst35 = ( nodeConst28 + vec2<i32>( -1, -1 ) );
	nodeVar22 = textureLoad( nodeUniform2, clamp( nodeConst35, vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst36 = fn34( nodeVar22 );
	let nodeConst37 = ( ( nodeConst2 - ( vec2<f32>( nodeConst35 ) + ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) ) * nodeConst27 );
	let nodeConst38 = dot( nodeConst37, nodeConst37 );
	let nodeConst39 = max( ( 1.0 - ( nodeConst38 * 0.25 ) ), 0.0 );
	let nodeConst40 = ( ( ( 1.0 - nodeConst38 ) * ( nodeConst39 * nodeConst39 ) ) * nodeConst39 );
	nodeVar14 = ( nodeVar14 + ( nodeConst36 * vec4<f32>( nodeConst40 ) ) );
	nodeVar15 = ( nodeVar15 + nodeConst40 );
	nodeVar16 = ( nodeVar16 + nodeConst36 );
	nodeVar17 = ( nodeVar17 + ( nodeConst36 * nodeConst36 ) );
	let nodeConst41 = ( nodeConst28 + vec2<i32>( 0, -1 ) );
	nodeVar23 = textureLoad( nodeUniform2, clamp( nodeConst41, vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst42 = fn34( nodeVar23 );
	let nodeConst43 = ( ( nodeConst2 - ( vec2<f32>( nodeConst41 ) + ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) ) * nodeConst27 );
	let nodeConst44 = dot( nodeConst43, nodeConst43 );
	let nodeConst45 = max( ( 1.0 - ( nodeConst44 * 0.25 ) ), 0.0 );
	let nodeConst46 = ( ( ( 1.0 - nodeConst44 ) * ( nodeConst45 * nodeConst45 ) ) * nodeConst45 );
	nodeVar14 = ( nodeVar14 + ( nodeConst42 * vec4<f32>( nodeConst46 ) ) );
	nodeVar15 = ( nodeVar15 + nodeConst46 );
	nodeVar16 = ( nodeVar16 + nodeConst42 );
	nodeVar17 = ( nodeVar17 + ( nodeConst42 * nodeConst42 ) );
	let nodeConst47 = ( nodeConst28 + vec2<i32>( 1, -1 ) );
	nodeVar24 = textureLoad( nodeUniform2, clamp( nodeConst47, vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst48 = fn34( nodeVar24 );
	let nodeConst49 = ( ( nodeConst2 - ( vec2<f32>( nodeConst47 ) + ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) ) * nodeConst27 );
	let nodeConst50 = dot( nodeConst49, nodeConst49 );
	let nodeConst51 = max( ( 1.0 - ( nodeConst50 * 0.25 ) ), 0.0 );
	let nodeConst52 = ( ( ( 1.0 - nodeConst50 ) * ( nodeConst51 * nodeConst51 ) ) * nodeConst51 );
	nodeVar14 = ( nodeVar14 + ( nodeConst48 * vec4<f32>( nodeConst52 ) ) );
	nodeVar15 = ( nodeVar15 + nodeConst52 );
	nodeVar16 = ( nodeVar16 + nodeConst48 );
	nodeVar17 = ( nodeVar17 + ( nodeConst48 * nodeConst48 ) );
	let nodeConst53 = ( nodeConst28 + vec2<i32>( -1, 0 ) );
	nodeVar25 = textureLoad( nodeUniform2, clamp( nodeConst53, vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst54 = fn34( nodeVar25 );
	let nodeConst55 = ( ( nodeConst2 - ( vec2<f32>( nodeConst53 ) + ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) ) * nodeConst27 );
	let nodeConst56 = dot( nodeConst55, nodeConst55 );
	let nodeConst57 = max( ( 1.0 - ( nodeConst56 * 0.25 ) ), 0.0 );
	let nodeConst58 = ( ( ( 1.0 - nodeConst56 ) * ( nodeConst57 * nodeConst57 ) ) * nodeConst57 );
	nodeVar14 = ( nodeVar14 + ( nodeConst54 * vec4<f32>( nodeConst58 ) ) );
	nodeVar15 = ( nodeVar15 + nodeConst58 );
	nodeVar16 = ( nodeVar16 + nodeConst54 );
	nodeVar17 = ( nodeVar17 + ( nodeConst54 * nodeConst54 ) );
	let nodeConst59 = ( nodeConst28 + vec2<i32>( 1, 0 ) );
	nodeVar26 = textureLoad( nodeUniform2, clamp( nodeConst59, vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst60 = fn34( nodeVar26 );
	let nodeConst61 = ( ( nodeConst2 - ( vec2<f32>( nodeConst59 ) + ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) ) * nodeConst27 );
	let nodeConst62 = dot( nodeConst61, nodeConst61 );
	let nodeConst63 = max( ( 1.0 - ( nodeConst62 * 0.25 ) ), 0.0 );
	let nodeConst64 = ( ( ( 1.0 - nodeConst62 ) * ( nodeConst63 * nodeConst63 ) ) * nodeConst63 );
	nodeVar14 = ( nodeVar14 + ( nodeConst60 * vec4<f32>( nodeConst64 ) ) );
	nodeVar15 = ( nodeVar15 + nodeConst64 );
	nodeVar16 = ( nodeVar16 + nodeConst60 );
	nodeVar17 = ( nodeVar17 + ( nodeConst60 * nodeConst60 ) );
	let nodeConst65 = ( nodeConst28 + vec2<i32>( -1, 1 ) );
	nodeVar27 = textureLoad( nodeUniform2, clamp( nodeConst65, vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst66 = fn34( nodeVar27 );
	let nodeConst67 = ( ( nodeConst2 - ( vec2<f32>( nodeConst65 ) + ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) ) * nodeConst27 );
	let nodeConst68 = dot( nodeConst67, nodeConst67 );
	let nodeConst69 = max( ( 1.0 - ( nodeConst68 * 0.25 ) ), 0.0 );
	let nodeConst70 = ( ( ( 1.0 - nodeConst68 ) * ( nodeConst69 * nodeConst69 ) ) * nodeConst69 );
	nodeVar14 = ( nodeVar14 + ( nodeConst66 * vec4<f32>( nodeConst70 ) ) );
	nodeVar15 = ( nodeVar15 + nodeConst70 );
	nodeVar16 = ( nodeVar16 + nodeConst66 );
	nodeVar17 = ( nodeVar17 + ( nodeConst66 * nodeConst66 ) );
	let nodeConst71 = ( nodeConst28 + vec2<i32>( 0, 1 ) );
	nodeVar28 = textureLoad( nodeUniform2, clamp( nodeConst71, vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst72 = fn34( nodeVar28 );
	let nodeConst73 = ( ( nodeConst2 - ( vec2<f32>( nodeConst71 ) + ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) ) * nodeConst27 );
	let nodeConst74 = dot( nodeConst73, nodeConst73 );
	let nodeConst75 = max( ( 1.0 - ( nodeConst74 * 0.25 ) ), 0.0 );
	let nodeConst76 = ( ( ( 1.0 - nodeConst74 ) * ( nodeConst75 * nodeConst75 ) ) * nodeConst75 );
	nodeVar14 = ( nodeVar14 + ( nodeConst72 * vec4<f32>( nodeConst76 ) ) );
	nodeVar15 = ( nodeVar15 + nodeConst76 );
	nodeVar16 = ( nodeVar16 + nodeConst72 );
	nodeVar17 = ( nodeVar17 + ( nodeConst72 * nodeConst72 ) );
	let nodeConst77 = ( nodeConst28 + vec2<i32>( 1, 1 ) );
	nodeVar29 = textureLoad( nodeUniform2, clamp( nodeConst77, vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) ) ), u32( 0u ) );
	let nodeConst78 = fn34( nodeVar29 );
	let nodeConst79 = ( ( nodeConst2 - ( vec2<f32>( nodeConst77 ) + ( vec2<f32>( 0.5, 0.5 ) + object.nodeUniform3 ) ) ) * nodeConst27 );
	let nodeConst80 = dot( nodeConst79, nodeConst79 );
	let nodeConst81 = max( ( 1.0 - ( nodeConst80 * 0.25 ) ), 0.0 );
	let nodeConst82 = ( ( ( 1.0 - nodeConst80 ) * ( nodeConst81 * nodeConst81 ) ) * nodeConst81 );
	nodeVar14 = ( nodeVar14 + ( nodeConst78 * vec4<f32>( nodeConst82 ) ) );
	nodeVar15 = ( nodeVar15 + nodeConst82 );
	nodeVar16 = ( nodeVar16 + nodeConst78 );
	nodeVar17 = ( nodeVar17 + ( nodeConst78 * nodeConst78 ) );
	let nodeConst83 = ( nodeVar16 / vec4<f32>( 9.0 ) );
	let nodeConst84 = dot( nodeConst83.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	let nodeConst85 = ( nodeVar15 > 0.00001 );

	if ( nodeConst85 ) {

		nodeVar30 = ( nodeVar15 * ( nodeConst27.x * nodeConst27.y ) );

	} else {

		nodeVar30 = 0.0;

	}

	nodeVar31 = ( nodeVar30 * 0.025 );

	if ( nodeConst26 ) {

		let nodeConst86 = clamp( ( length( ( ( nodeVarying0 - nodeConst22 ) * nodeConst1 ) ) / 128.0 ), 0.0, 1.0 );
		nodeVar32 = clamp( ( nodeVar31 + nodeConst86 ), 0.0, 1.0 );

	} else {

		nodeVar32 = 1.0;

	}

	nodeVar31 = nodeVar32;

	if ( nodeConst85 ) {

		nodeVar33 = clamp( ( nodeVar14 / vec4<f32>( max( nodeVar15, 0.00001 ) ) ), min( min( min( min( min( min( min( min( nodeConst30, nodeConst36 ), nodeConst42 ), nodeConst48 ), nodeConst54 ), nodeConst60 ), nodeConst66 ), nodeConst72 ), nodeConst78 ), max( max( max( max( max( max( max( max( nodeConst30, nodeConst36 ), nodeConst42 ), nodeConst48 ), nodeConst54 ), nodeConst60 ), nodeConst66 ), nodeConst72 ), nodeConst78 ) );

	} else {

		nodeVar33 = nodeConst30;

	}

	let nodeConst87 = ( nodeVar33 * vec4<f32>( ( 1.0 / ( max( max( nodeVar33.x, nodeVar33.y ), nodeVar33.z ) + 1.0 ) ) ) );
	let nodeConst86 = clamp( ( length( ( ( nodeVarying0 - nodeConst22 ) * nodeConst1 ) ) / 128.0 ), 0.0, 1.0 );
	let nodeConst88 = ( 1.0 - nodeConst86 );
	let nodeConst89 = ( sqrt( max( ( ( nodeVar17 / vec4<f32>( 9.0 ) ) - ( nodeConst83 * nodeConst83 ) ), vec4<f32>( 0.0 ) ) ) * vec4<f32>( mix( 0.5, 1.0, ( nodeConst88 * nodeConst88 ) ) ) );
	let nodeConst90 = ( nodeConst83 - nodeConst89 );
	let nodeConst91 = ( nodeConst83 + nodeConst89 );
	nodeVar34 = textureSample( nodeUniform9, nodeUniform9_sampler, nodeConst22 );
	let nodeConst92 = fn34( nodeVar34 );

	if ( ( nodeConst23 && ( ! ( abs( ( nodeVar12.closestDepth - nodeConst25 ) ) > 0.0005 ) ) ) ) {

		nodeVar35 = smoothstep( 0.0, 0.2, ( abs( ( dot( nodeVar33.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - nodeConst84 ) ) / nodeConst84 ) );

	} else {

		nodeVar35 = 0.0;

	}

	let nodeConst93 = mix( fn142( clamp( nodeConst83, nodeConst90, nodeConst91 ), nodeConst92, nodeConst90, nodeConst91 ), nodeConst92, nodeVar35 );
	let nodeConst94 = ( nodeConst93 * vec4<f32>( ( 1.0 / ( max( max( nodeConst93.x, nodeConst93.y ), nodeConst93.z ) + 1.0 ) ) ) );
	let nodeConst95 = dot( nodeConst87.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	let nodeConst96 = dot( nodeConst94.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	let nodeConst97 = ( nodeVar31 / ( nodeConst95 + 1.0 ) );
	let nodeConst98 = ( ( 1.0 - nodeVar31 ) / ( nodeConst96 + 1.0 ) );

	// result

	output.color = ( ( ( nodeVar33 * vec4<f32>( nodeConst97 ) ) + ( nodeConst93 * vec4<f32>( nodeConst98 ) ) ) / vec4<f32>( max( ( nodeConst97 + nodeConst98 ), 0.00001 ) ) );

	return output;

}
