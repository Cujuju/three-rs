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
@binding( 6 ) @group( 0 ) var nodeUniform7 : texture_depth_2d;
@binding( 7 ) @group( 0 ) var nodeUniform8_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform8 : texture_2d<f32>;

struct objectStruct {
	nodeUniform3 : vec2<f32>,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : mat4x4<f32>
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
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : vec2<u32>;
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

// codes
fn fn145 ( velocityUV : vec2<f32>, textureSize : vec2<i32> ) -> f32 {

	

	let nodeConst0 = abs( fract( ( velocityUV * vec2<f32>( textureSize ) ) ) );
	let nodeConst1 = max( nodeConst0, ( vec2<f32>( 1.0 ) - nodeConst0 ) );

	return ( ( 1.0 - ( nodeConst1.x * nodeConst1.y ) ) / 0.75 );

}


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
fn main( @location( 0 ) nodeVarying0 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = 2.0;
	nodeVar1 = vec2<f32>( 0.0, 0.0 );
	nodeVar2 = -1.0;
	let nodeConst0 = ( vec2<f32>( textureDimensions( nodeUniform1, 0 ) ) - vec2<f32>( 1.0 ) );
	let nodeConst1 = ( nodeVarying0 * vec2<f32>( textureDimensions( nodeUniform2, 0 ) ) );
	let nodeConst2 = clamp( ( nodeConst1 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar3 = textureLoad( nodeUniform1, vec2<i32>( nodeConst2 ), u32( 0u ) );
	let nodeConst3 = nodeVar3;

	if ( ( nodeConst3 < nodeVar0 ) ) {

		nodeVar0 = nodeConst3;
		nodeVar1 = nodeConst2;
		

	}


	if ( ( nodeConst3 > nodeVar2 ) ) {

		nodeVar2 = nodeConst3;
		

	}

	let nodeConst4 = clamp( ( nodeConst1 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar4 = textureLoad( nodeUniform1, vec2<i32>( nodeConst4 ), u32( 0u ) );
	let nodeConst5 = nodeVar4;

	if ( ( nodeConst5 < nodeVar0 ) ) {

		nodeVar0 = nodeConst5;
		nodeVar1 = nodeConst4;
		

	}


	if ( ( nodeConst5 > nodeVar2 ) ) {

		nodeVar2 = nodeConst5;
		

	}

	let nodeConst6 = clamp( ( nodeConst1 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar5 = textureLoad( nodeUniform1, vec2<i32>( nodeConst6 ), u32( 0u ) );
	let nodeConst7 = nodeVar5;

	if ( ( nodeConst7 < nodeVar0 ) ) {

		nodeVar0 = nodeConst7;
		nodeVar1 = nodeConst6;
		

	}


	if ( ( nodeConst7 > nodeVar2 ) ) {

		nodeVar2 = nodeConst7;
		

	}

	let nodeConst8 = clamp( ( nodeConst1 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar6 = textureLoad( nodeUniform1, vec2<i32>( nodeConst8 ), u32( 0u ) );
	let nodeConst9 = nodeVar6;

	if ( ( nodeConst9 < nodeVar0 ) ) {

		nodeVar0 = nodeConst9;
		nodeVar1 = nodeConst8;
		

	}


	if ( ( nodeConst9 > nodeVar2 ) ) {

		nodeVar2 = nodeConst9;
		

	}

	let nodeConst10 = clamp( ( nodeConst1 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar7 = textureLoad( nodeUniform1, vec2<i32>( nodeConst10 ), u32( 0u ) );
	let nodeConst11 = nodeVar7;

	if ( ( nodeConst11 < nodeVar0 ) ) {

		nodeVar0 = nodeConst11;
		nodeVar1 = nodeConst10;
		

	}


	if ( ( nodeConst11 > nodeVar2 ) ) {

		nodeVar2 = nodeConst11;
		

	}

	let nodeConst12 = clamp( ( nodeConst1 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar8 = textureLoad( nodeUniform1, vec2<i32>( nodeConst12 ), u32( 0u ) );
	let nodeConst13 = nodeVar8;

	if ( ( nodeConst13 < nodeVar0 ) ) {

		nodeVar0 = nodeConst13;
		nodeVar1 = nodeConst12;
		

	}


	if ( ( nodeConst13 > nodeVar2 ) ) {

		nodeVar2 = nodeConst13;
		

	}

	let nodeConst14 = clamp( ( nodeConst1 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar9 = textureLoad( nodeUniform1, vec2<i32>( nodeConst14 ), u32( 0u ) );
	let nodeConst15 = nodeVar9;

	if ( ( nodeConst15 < nodeVar0 ) ) {

		nodeVar0 = nodeConst15;
		nodeVar1 = nodeConst14;
		

	}


	if ( ( nodeConst15 > nodeVar2 ) ) {

		nodeVar2 = nodeConst15;
		

	}

	let nodeConst16 = clamp( ( nodeConst1 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar10 = textureLoad( nodeUniform1, vec2<i32>( nodeConst16 ), u32( 0u ) );
	let nodeConst17 = nodeVar10;

	if ( ( nodeConst17 < nodeVar0 ) ) {

		nodeVar0 = nodeConst17;
		nodeVar1 = nodeConst16;
		

	}


	if ( ( nodeConst17 > nodeVar2 ) ) {

		nodeVar2 = nodeConst17;
		

	}

	let nodeConst18 = clamp( ( nodeConst1 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst0 );
	nodeVar11 = textureLoad( nodeUniform1, vec2<i32>( nodeConst18 ), u32( 0u ) );
	let nodeConst19 = nodeVar11;

	if ( ( nodeConst19 < nodeVar0 ) ) {

		nodeVar0 = nodeConst19;
		nodeVar1 = nodeConst18;
		

	}


	if ( ( nodeConst19 > nodeVar2 ) ) {

		nodeVar2 = nodeConst19;
		

	}

	nodeVar12 = StructType0( nodeVar0, nodeVar1, nodeVar2 );
	nodeVar13 = textureLoad( nodeUniform0, vec2<i32>( nodeVar12.closestPositionTexel ), u32( 0u ) );
	let nodeConst20 = ( nodeVarying0 - ( nodeVar13.xy * vec2<f32>( 0.5, -0.5 ) ) );
	nodeVar14 = 0.05;
	nodeVar14 = ( nodeVar14 + ( fn145( ( nodeVarying0 - nodeConst20 ), vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) ) * 0.25 ) );
	nodeVar17 = textureDimensions( nodeUniform7, u32( 0 ) );
	nodeVar16 = textureLoad( nodeUniform7, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst20 ) * vec2<f32>( nodeVar17 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar17 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst21 = ( object.nodeUniform6 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst20.x, ( 1.0 - nodeConst20.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar16 ), 1.0 ) );

	if ( ( ( all( ( nodeConst20 >= vec2<f32>( 0.0 ) ) ) && all( ( nodeConst20 <= vec2<f32>( 1.0 ) ) ) ) && ( ( ( nodeVar12.farthestDepth - nodeVar12.closestDepth ) > 0.001 ) || ( ! ( ( nodeVar12.closestDepth - ( ( ( object.nodeUniform3.x + ( object.nodeUniform4 * vec4<f32>( ( object.nodeUniform5 * vec4<f32>( ( nodeConst21.xyz / vec3<f32>( nodeConst21.w ) ), 1.0 ) ).xyz, 1.0 ) ).z ) * object.nodeUniform3.y ) / ( ( object.nodeUniform3.y - object.nodeUniform3.x ) * ( object.nodeUniform4 * vec4<f32>( ( object.nodeUniform5 * vec4<f32>( ( nodeConst21.xyz / vec3<f32>( nodeConst21.w ) ), 1.0 ) ).xyz, 1.0 ) ).z ) ) ) > 0.0005 ) ) ) ) ) {

		let nodeConst22 = clamp( ( length( ( ( nodeVarying0 - nodeConst20 ) * vec2<f32>( textureDimensions( nodeUniform2, 0 ) ) ) ) / 128.0 ), 0.0, 1.0 );
		nodeVar15 = clamp( ( nodeVar14 + nodeConst22 ), 0.0, 1.0 );

	} else {

		nodeVar15 = 1.0;

	}

	nodeVar14 = nodeVar15;
	nodeVar18 = textureSample( nodeUniform2, nodeUniform2_sampler, nodeVarying0 );
	let nodeConst23 = fn34( nodeVar18 );
	let nodeConst24 = ( nodeConst23 * vec4<f32>( ( 1.0 / ( max( max( nodeConst23.x, nodeConst23.y ), nodeConst23.z ) + 1.0 ) ) ) );
	nodeVar19 = nodeConst23;
	nodeVar20 = ( nodeConst23 * nodeConst23 );
	let nodeConst25 = ( vec2<i32>( textureDimensions( nodeUniform2, 0 ) ) - vec2<i32>( i32( 1.0 ) ) );
	nodeVar21 = textureLoad( nodeUniform2, clamp( ( vec2<i32>( nodeConst1 ) + vec2<i32>( -1, -1 ) ), vec2<i32>( 0, 0 ), nodeConst25 ), u32( 0u ) );
	let nodeConst26 = fn34( nodeVar21 );
	nodeVar19 = ( nodeVar19 + nodeConst26 );
	nodeVar20 = ( nodeVar20 + ( nodeConst26 * nodeConst26 ) );
	nodeVar22 = textureLoad( nodeUniform2, clamp( ( vec2<i32>( nodeConst1 ) + vec2<i32>( -1, 1 ) ), vec2<i32>( 0, 0 ), nodeConst25 ), u32( 0u ) );
	let nodeConst27 = fn34( nodeVar22 );
	nodeVar19 = ( nodeVar19 + nodeConst27 );
	nodeVar20 = ( nodeVar20 + ( nodeConst27 * nodeConst27 ) );
	nodeVar23 = textureLoad( nodeUniform2, clamp( ( vec2<i32>( nodeConst1 ) + vec2<i32>( 1, -1 ) ), vec2<i32>( 0, 0 ), nodeConst25 ), u32( 0u ) );
	let nodeConst28 = fn34( nodeVar23 );
	nodeVar19 = ( nodeVar19 + nodeConst28 );
	nodeVar20 = ( nodeVar20 + ( nodeConst28 * nodeConst28 ) );
	nodeVar24 = textureLoad( nodeUniform2, clamp( ( vec2<i32>( nodeConst1 ) + vec2<i32>( 1, 1 ) ), vec2<i32>( 0, 0 ), nodeConst25 ), u32( 0u ) );
	let nodeConst29 = fn34( nodeVar24 );
	nodeVar19 = ( nodeVar19 + nodeConst29 );
	nodeVar20 = ( nodeVar20 + ( nodeConst29 * nodeConst29 ) );
	nodeVar25 = textureLoad( nodeUniform2, clamp( ( vec2<i32>( nodeConst1 ) + vec2<i32>( 1, 0 ) ), vec2<i32>( 0, 0 ), nodeConst25 ), u32( 0u ) );
	let nodeConst30 = fn34( nodeVar25 );
	nodeVar19 = ( nodeVar19 + nodeConst30 );
	nodeVar20 = ( nodeVar20 + ( nodeConst30 * nodeConst30 ) );
	nodeVar26 = textureLoad( nodeUniform2, clamp( ( vec2<i32>( nodeConst1 ) + vec2<i32>( 0, -1 ) ), vec2<i32>( 0, 0 ), nodeConst25 ), u32( 0u ) );
	let nodeConst31 = fn34( nodeVar26 );
	nodeVar19 = ( nodeVar19 + nodeConst31 );
	nodeVar20 = ( nodeVar20 + ( nodeConst31 * nodeConst31 ) );
	nodeVar27 = textureLoad( nodeUniform2, clamp( ( vec2<i32>( nodeConst1 ) + vec2<i32>( 0, 1 ) ), vec2<i32>( 0, 0 ), nodeConst25 ), u32( 0u ) );
	let nodeConst32 = fn34( nodeVar27 );
	nodeVar19 = ( nodeVar19 + nodeConst32 );
	nodeVar20 = ( nodeVar20 + ( nodeConst32 * nodeConst32 ) );
	nodeVar28 = textureLoad( nodeUniform2, clamp( ( vec2<i32>( nodeConst1 ) + vec2<i32>( -1, 0 ) ), vec2<i32>( 0, 0 ), nodeConst25 ), u32( 0u ) );
	let nodeConst33 = fn34( nodeVar28 );
	nodeVar19 = ( nodeVar19 + nodeConst33 );
	nodeVar20 = ( nodeVar20 + ( nodeConst33 * nodeConst33 ) );
	let nodeConst34 = ( nodeVar19 / vec4<f32>( 9.0 ) );
	let nodeConst22 = clamp( ( length( ( ( nodeVarying0 - nodeConst20 ) * vec2<f32>( textureDimensions( nodeUniform2, 0 ) ) ) ) / 128.0 ), 0.0, 1.0 );
	let nodeConst35 = ( 1.0 - nodeConst22 );
	let nodeConst36 = ( sqrt( max( ( ( nodeVar20 / vec4<f32>( 9.0 ) ) - ( nodeConst34 * nodeConst34 ) ), vec4<f32>( 0.0 ) ) ) * vec4<f32>( mix( 0.5, 1.0, ( nodeConst35 * nodeConst35 ) ) ) );
	let nodeConst37 = ( nodeConst34 - nodeConst36 );
	let nodeConst38 = ( nodeConst34 + nodeConst36 );
	nodeVar29 = textureSample( nodeUniform8, nodeUniform8_sampler, nodeConst20 );
	let nodeConst39 = fn142( clamp( nodeConst34, nodeConst37, nodeConst38 ), fn34( nodeVar29 ), nodeConst37, nodeConst38 );
	let nodeConst40 = ( nodeConst39 * vec4<f32>( ( 1.0 / ( max( max( nodeConst39.x, nodeConst39.y ), nodeConst39.z ) + 1.0 ) ) ) );
	let nodeConst41 = dot( nodeConst24.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	let nodeConst42 = dot( nodeConst40.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	let nodeConst43 = ( nodeVar14 / ( nodeConst41 + 1.0 ) );
	let nodeConst44 = ( ( 1.0 - nodeVar14 ) / ( nodeConst42 + 1.0 ) );

	// result

	output.color = ( ( ( nodeConst23 * vec4<f32>( nodeConst43 ) ) + ( nodeConst39 * vec4<f32>( nodeConst44 ) ) ) / vec4<f32>( max( ( nodeConst43 + nodeConst44 ), 0.00001 ) ) );

	return output;

}
