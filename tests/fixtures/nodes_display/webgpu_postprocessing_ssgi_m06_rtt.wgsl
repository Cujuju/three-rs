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
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;
@binding( 2 ) @group( 0 ) var nodeUniform1 : texture_depth_2d;
@binding( 4 ) @group( 0 ) var nodeUniform6 : texture_depth_2d;
@binding( 5 ) @group( 0 ) var nodeUniform8_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform8 : texture_2d<f32>;

struct objectStruct {
	nodeUniform2 : vec2<f32>,
	nodeUniform3 : vec2<f32>,
	nodeUniform4 : u32,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform7 : vec2<f32>
};
@binding( 3 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : bool;
var<private> nodeVar13 : vec3<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec2<u32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}



@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec2<f32>( textureDimensions( nodeUniform0, 0 ) );
	let nodeConst1 = vec2<i32>( ( nodeVarying0 * nodeConst0 ) );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst1, u32( 0u ) );
	let nodeConst2 = nodeVar0;
	nodeVar1 = textureLoad( nodeUniform1, nodeConst1, u32( 0u ) );
	let nodeConst3 = nodeVar1;
	let nodeConst4 = ( ( ( object.nodeUniform2.x * object.nodeUniform2.y ) / ( ( ( object.nodeUniform2.y - object.nodeUniform2.x ) * nodeConst3 ) - object.nodeUniform2.y ) ) - nodeConst2.z );
	let nodeConst5 = ( ( nodeVarying0 - ( nodeConst2.xy * vec2<f32>( 0.5, -0.5 ) ) ) + object.nodeUniform3 );
	let nodeConst6 = ( nodeConst1 + vec2<i32>( 1, 0 ) );
	nodeVar3 = textureLoad( nodeUniform1, nodeConst6, u32( 0u ) );
	nodeVar4 = textureLoad( nodeUniform0, nodeConst6, u32( 0u ) );
	let nodeConst7 = ( ( ( ( object.nodeUniform2.x * object.nodeUniform2.y ) / ( ( ( object.nodeUniform2.y - object.nodeUniform2.x ) * nodeVar3 ) - object.nodeUniform2.y ) ) - nodeVar4.z ) - nodeConst4 );
	let nodeConst8 = ( nodeConst1 + vec2<i32>( -1, 0 ) );
	nodeVar5 = textureLoad( nodeUniform1, nodeConst8, u32( 0u ) );
	nodeVar6 = textureLoad( nodeUniform0, nodeConst8, u32( 0u ) );
	let nodeConst9 = ( nodeConst4 - ( ( ( object.nodeUniform2.x * object.nodeUniform2.y ) / ( ( ( object.nodeUniform2.y - object.nodeUniform2.x ) * nodeVar5 ) - object.nodeUniform2.y ) ) - nodeVar6.z ) );

	if ( ( abs( nodeConst7 ) < abs( nodeConst9 ) ) ) {

		nodeVar2 = nodeConst7;

	} else {

		nodeVar2 = nodeConst9;

	}

	let nodeConst10 = ( nodeConst1 + vec2<i32>( 0, 1 ) );
	nodeVar8 = textureLoad( nodeUniform1, nodeConst10, u32( 0u ) );
	nodeVar9 = textureLoad( nodeUniform0, nodeConst10, u32( 0u ) );
	let nodeConst11 = ( ( ( ( object.nodeUniform2.x * object.nodeUniform2.y ) / ( ( ( object.nodeUniform2.y - object.nodeUniform2.x ) * nodeVar8 ) - object.nodeUniform2.y ) ) - nodeVar9.z ) - nodeConst4 );
	let nodeConst12 = ( nodeConst1 + vec2<i32>( 0, -1 ) );
	nodeVar10 = textureLoad( nodeUniform1, nodeConst12, u32( 0u ) );
	nodeVar11 = textureLoad( nodeUniform0, nodeConst12, u32( 0u ) );
	let nodeConst13 = ( nodeConst4 - ( ( ( object.nodeUniform2.x * object.nodeUniform2.y ) / ( ( ( object.nodeUniform2.y - object.nodeUniform2.x ) * nodeVar10 ) - object.nodeUniform2.y ) ) - nodeVar11.z ) );

	if ( ( abs( nodeConst11 ) < abs( nodeConst13 ) ) ) {

		nodeVar7 = nodeConst11;

	} else {

		nodeVar7 = nodeConst13;

	}

	let nodeConst14 = vec2<f32>( nodeVar2, nodeVar7 );
	let nodeConst15 = ( ( nodeConst5 * nodeConst0 ) - vec2<f32>( 0.5 ) );
	nodeVar12 = bool( object.nodeUniform4 );
	let nodeConst16 = ( ( ( nodeVar12 && ( ! ( nodeConst3 >= 1.0 ) ) ) && all( ( nodeConst5 >= vec2<f32>( 0.0 ) ) ) ) && all( ( nodeConst5 <= vec2<f32>( 1.0 ) ) ) );
	let nodeConst17 = max( ( ( ( abs( object.nodeUniform5[ 1u ].y ) * abs( nodeConst4 ) ) * 3.0 ) / nodeConst0.y ), 0.001 );
	nodeVar13 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar14 = 0.0;
	let nodeConst18 = floor( nodeConst15 );
	let nodeConst19 = ( ( ( nodeConst18 + vec2<f32>( 0.0, 0.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst0 );
	nodeVar16 = textureDimensions( nodeUniform6, u32( 0 ) );
	nodeVar15 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst19 ) * vec2<f32>( nodeVar16 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar16 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst20 = nodeVar15;
	let nodeConst21 = fract( nodeConst15 );
	let nodeConst22 = ( ( ( 1.0 - nodeConst21.x ) * ( 1.0 - nodeConst21.y ) ) * f32( ( ( ! ( nodeConst20 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform7.x * object.nodeUniform7.y ) / ( ( ( object.nodeUniform7.y - object.nodeUniform7.x ) * nodeConst20 ) - object.nodeUniform7.y ) ) - ( nodeConst4 + dot( nodeConst14, ( vec2<f32>( 0.0, 0.0 ) - nodeConst21 ) ) ) ) ) <= nodeConst17 ) ) ) );
	nodeVar17 = textureSample( nodeUniform8, nodeUniform8_sampler, nodeConst19 );
	nodeVar13 = ( nodeVar13 + ( nodeVar17.xyz * vec3<f32>( nodeConst22 ) ) );
	nodeVar14 = ( nodeVar14 + nodeConst22 );
	let nodeConst23 = ( ( ( nodeConst18 + vec2<f32>( 1.0, 0.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst0 );
	nodeVar18 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst23 ) * vec2<f32>( nodeVar16 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar16 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst24 = nodeVar18;
	let nodeConst25 = ( ( nodeConst21.x * ( 1.0 - nodeConst21.y ) ) * f32( ( ( ! ( nodeConst24 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform7.x * object.nodeUniform7.y ) / ( ( ( object.nodeUniform7.y - object.nodeUniform7.x ) * nodeConst24 ) - object.nodeUniform7.y ) ) - ( nodeConst4 + dot( nodeConst14, ( vec2<f32>( 1.0, 0.0 ) - nodeConst21 ) ) ) ) ) <= nodeConst17 ) ) ) );
	nodeVar19 = textureSample( nodeUniform8, nodeUniform8_sampler, nodeConst23 );
	nodeVar13 = ( nodeVar13 + ( nodeVar19.xyz * vec3<f32>( nodeConst25 ) ) );
	nodeVar14 = ( nodeVar14 + nodeConst25 );
	let nodeConst26 = ( ( ( nodeConst18 + vec2<f32>( 0.0, 1.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst0 );
	nodeVar20 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst26 ) * vec2<f32>( nodeVar16 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar16 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst27 = nodeVar20;
	let nodeConst28 = ( ( ( 1.0 - nodeConst21.x ) * nodeConst21.y ) * f32( ( ( ! ( nodeConst27 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform7.x * object.nodeUniform7.y ) / ( ( ( object.nodeUniform7.y - object.nodeUniform7.x ) * nodeConst27 ) - object.nodeUniform7.y ) ) - ( nodeConst4 + dot( nodeConst14, ( vec2<f32>( 0.0, 1.0 ) - nodeConst21 ) ) ) ) ) <= nodeConst17 ) ) ) );
	nodeVar21 = textureSample( nodeUniform8, nodeUniform8_sampler, nodeConst26 );
	nodeVar13 = ( nodeVar13 + ( nodeVar21.xyz * vec3<f32>( nodeConst28 ) ) );
	nodeVar14 = ( nodeVar14 + nodeConst28 );
	let nodeConst29 = ( ( ( nodeConst18 + vec2<f32>( 1.0, 1.0 ) ) + vec2<f32>( 0.5 ) ) / nodeConst0 );
	nodeVar22 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst29 ) * vec2<f32>( nodeVar16 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar16 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst30 = nodeVar22;
	let nodeConst31 = ( ( nodeConst21.x * nodeConst21.y ) * f32( ( ( ! ( nodeConst30 >= 1.0 ) ) && ( abs( ( ( ( object.nodeUniform7.x * object.nodeUniform7.y ) / ( ( ( object.nodeUniform7.y - object.nodeUniform7.x ) * nodeConst30 ) - object.nodeUniform7.y ) ) - ( nodeConst4 + dot( nodeConst14, ( vec2<f32>( 1.0, 1.0 ) - nodeConst21 ) ) ) ) ) <= nodeConst17 ) ) ) );
	nodeVar23 = textureSample( nodeUniform8, nodeUniform8_sampler, nodeConst29 );
	nodeVar13 = ( nodeVar13 + ( nodeVar23.xyz * vec3<f32>( nodeConst31 ) ) );
	nodeVar14 = ( nodeVar14 + nodeConst31 );

	if ( nodeConst16 ) {

		nodeVar24 = vec4<f32>( ( nodeVar13 / vec3<f32>( max( nodeVar14, 0.000001 ) ) ), nodeVar14 );

	} else {

		nodeVar24 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

	}


	// result

	output.color = nodeVar24;

	return output;

}
