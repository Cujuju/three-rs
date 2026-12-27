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
@binding( 0 ) @group( 1 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform0 : texture_2d<f32>;
@binding( 2 ) @group( 1 ) var nodeUniform1_sampler : sampler;
@binding( 3 ) @group( 1 ) var nodeUniform1 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform6 : texture_depth_multisampled_2d;

struct renderStruct {
	nodeUniform2 : vec2<f32>,
	nodeUniform8 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform7 : f32
};
@binding( 4 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec2<u32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : f32;
var<private> nodeVar52 : f32;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : f32;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn4 ( color : vec4<f32> ) -> vec4<f32> {

	var nodeVar0 : vec4<f32>;


	if ( ( color.w == 0.0 ) ) {

		nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );

	} else {

		nodeVar0 = vec4<f32>( ( color.xyz / vec3<f32>( color.w ) ), color.w );

	}


	return nodeVar0;

}


fn fn49 ( color : vec3<f32> ) -> vec3<f32> {

	


	return ( ( ( color * ( color + vec3<f32>( 0.0245786 ) ) ) - vec3<f32>( 0.000090537 ) ) / ( ( color * ( ( color * vec3<f32>( 0.983729 ) ) + vec3<f32>( 0.432951 ) ) ) + vec3<f32>( 0.238081 ) ) );

}


fn fn50 ( color : vec3<f32>, exposure : f32 ) -> vec3<f32> {

	


	return clamp( ( mat3x3<f32>( 1.60475, -0.10208, -0.00327, -0.53108, 1.10813, -0.07276, -0.07367, -0.00605, 1.07602 ) * fn49( ( mat3x3<f32>( 0.59719, 0.076, 0.0284, 0.35458, 0.90834, 0.13383, 0.04823, 0.01566, 0.83777 ) * ( ( color * vec3<f32>( exposure ) ) / vec3<f32>( 0.6 ) ) ) ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );

}


fn fn2 ( color : vec3<f32> ) -> vec3<f32> {

	


	return mix( ( ( pow( color, vec3<f32>( 0.41666 ) ) * vec3<f32>( 1.055 ) ) - vec3<f32>( 0.055 ) ), ( color * vec3<f32>( 12.92 ) ), vec3<f32>( ( color <= vec3<f32>( 0.0031308 ) ) ) );

}


fn fn3 ( color : vec4<f32> ) -> vec4<f32> {

	


	return vec4<f32>( ( color.xyz * vec3<f32>( color.w ) ), color.w );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, nodeVarying0 );
	let nodeConst0 = nodeVar0;
	nodeVar1 = 0.0;
	nodeVar2 = 0.0;
	let nodeConst1 = ( fragCoord.xy / render.nodeUniform2 );
	let nodeConst2 = vec2<f32>( -2.0, -2.0 );
	let nodeConst3 = ( fwidth( nodeConst1 ) / vec2<f32>( object.nodeUniform3 ) );
	let nodeConst4 = ( nodeConst1 + ( nodeConst2 * nodeConst3 ) );
	nodeVar3 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst4 ).x;
	let nodeConst5 = ( -0.5 / max( ( object.nodeUniform4 * object.nodeUniform4 ), 0.01 ) );
	nodeVar5 = textureDimensions( nodeUniform6 );
	nodeVar4 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst4 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst6 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst4.x, ( 1.0 - nodeConst4.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar4 ), 1.0 ) );
	nodeVar6 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst1 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst7 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst1.x, ( 1.0 - nodeConst1.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar6 ), 1.0 ) );
	let nodeConst8 = max( ( - ( nodeConst7.xyz / vec3<f32>( nodeConst7.w ) ).z ), 0.001 );
	let nodeConst9 = ( ( max( ( - ( nodeConst6.xyz / vec3<f32>( nodeConst6.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst10 = ( ( object.nodeUniform7 * object.nodeUniform7 ) * -0.5 );
	let nodeConst11 = ( exp( ( ( ( nodeConst2.x * nodeConst2.x ) + ( nodeConst2.y * nodeConst2.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst9 * nodeConst9 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar3 * nodeConst11 ) );
	nodeVar2 = ( nodeVar2 + nodeConst11 );
	let nodeConst12 = vec2<f32>( -1.0, -2.0 );
	let nodeConst13 = ( nodeConst1 + ( nodeConst12 * nodeConst3 ) );
	nodeVar7 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst13 ).x;
	nodeVar8 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst13 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst14 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst13.x, ( 1.0 - nodeConst13.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar8 ), 1.0 ) );
	let nodeConst15 = ( ( max( ( - ( nodeConst14.xyz / vec3<f32>( nodeConst14.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst16 = ( exp( ( ( ( nodeConst12.x * nodeConst12.x ) + ( nodeConst12.y * nodeConst12.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst15 * nodeConst15 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar7 * nodeConst16 ) );
	nodeVar2 = ( nodeVar2 + nodeConst16 );
	let nodeConst17 = vec2<f32>( 0.0, -2.0 );
	let nodeConst18 = ( nodeConst1 + ( nodeConst17 * nodeConst3 ) );
	nodeVar9 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst18 ).x;
	nodeVar10 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst18 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst19 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst18.x, ( 1.0 - nodeConst18.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar10 ), 1.0 ) );
	let nodeConst20 = ( ( max( ( - ( nodeConst19.xyz / vec3<f32>( nodeConst19.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst21 = ( exp( ( ( ( nodeConst17.x * nodeConst17.x ) + ( nodeConst17.y * nodeConst17.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst20 * nodeConst20 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar9 * nodeConst21 ) );
	nodeVar2 = ( nodeVar2 + nodeConst21 );
	let nodeConst22 = vec2<f32>( 1.0, -2.0 );
	let nodeConst23 = ( nodeConst1 + ( nodeConst22 * nodeConst3 ) );
	nodeVar11 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst23 ).x;
	nodeVar12 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst23 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst24 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst23.x, ( 1.0 - nodeConst23.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar12 ), 1.0 ) );
	let nodeConst25 = ( ( max( ( - ( nodeConst24.xyz / vec3<f32>( nodeConst24.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst26 = ( exp( ( ( ( nodeConst22.x * nodeConst22.x ) + ( nodeConst22.y * nodeConst22.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst25 * nodeConst25 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar11 * nodeConst26 ) );
	nodeVar2 = ( nodeVar2 + nodeConst26 );
	let nodeConst27 = vec2<f32>( 2.0, -2.0 );
	let nodeConst28 = ( nodeConst1 + ( nodeConst27 * nodeConst3 ) );
	nodeVar13 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst28 ).x;
	nodeVar14 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst28 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst29 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst28.x, ( 1.0 - nodeConst28.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar14 ), 1.0 ) );
	let nodeConst30 = ( ( max( ( - ( nodeConst29.xyz / vec3<f32>( nodeConst29.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst31 = ( exp( ( ( ( nodeConst27.x * nodeConst27.x ) + ( nodeConst27.y * nodeConst27.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst30 * nodeConst30 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar13 * nodeConst31 ) );
	nodeVar2 = ( nodeVar2 + nodeConst31 );
	let nodeConst32 = vec2<f32>( -2.0, -1.0 );
	let nodeConst33 = ( nodeConst1 + ( nodeConst32 * nodeConst3 ) );
	nodeVar15 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst33 ).x;
	nodeVar16 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst33 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst34 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst33.x, ( 1.0 - nodeConst33.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar16 ), 1.0 ) );
	let nodeConst35 = ( ( max( ( - ( nodeConst34.xyz / vec3<f32>( nodeConst34.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst36 = ( exp( ( ( ( nodeConst32.x * nodeConst32.x ) + ( nodeConst32.y * nodeConst32.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst35 * nodeConst35 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar15 * nodeConst36 ) );
	nodeVar2 = ( nodeVar2 + nodeConst36 );
	let nodeConst37 = vec2<f32>( -1.0, -1.0 );
	let nodeConst38 = ( nodeConst1 + ( nodeConst37 * nodeConst3 ) );
	nodeVar17 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst38 ).x;
	nodeVar18 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst38 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst39 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst38.x, ( 1.0 - nodeConst38.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar18 ), 1.0 ) );
	let nodeConst40 = ( ( max( ( - ( nodeConst39.xyz / vec3<f32>( nodeConst39.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst41 = ( exp( ( ( ( nodeConst37.x * nodeConst37.x ) + ( nodeConst37.y * nodeConst37.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst40 * nodeConst40 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar17 * nodeConst41 ) );
	nodeVar2 = ( nodeVar2 + nodeConst41 );
	let nodeConst42 = vec2<f32>( 0.0, -1.0 );
	let nodeConst43 = ( nodeConst1 + ( nodeConst42 * nodeConst3 ) );
	nodeVar19 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst43 ).x;
	nodeVar20 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst43 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst44 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst43.x, ( 1.0 - nodeConst43.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar20 ), 1.0 ) );
	let nodeConst45 = ( ( max( ( - ( nodeConst44.xyz / vec3<f32>( nodeConst44.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst46 = ( exp( ( ( ( nodeConst42.x * nodeConst42.x ) + ( nodeConst42.y * nodeConst42.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst45 * nodeConst45 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar19 * nodeConst46 ) );
	nodeVar2 = ( nodeVar2 + nodeConst46 );
	let nodeConst47 = vec2<f32>( 1.0, -1.0 );
	let nodeConst48 = ( nodeConst1 + ( nodeConst47 * nodeConst3 ) );
	nodeVar21 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst48 ).x;
	nodeVar22 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst48 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst49 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst48.x, ( 1.0 - nodeConst48.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar22 ), 1.0 ) );
	let nodeConst50 = ( ( max( ( - ( nodeConst49.xyz / vec3<f32>( nodeConst49.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst51 = ( exp( ( ( ( nodeConst47.x * nodeConst47.x ) + ( nodeConst47.y * nodeConst47.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst50 * nodeConst50 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar21 * nodeConst51 ) );
	nodeVar2 = ( nodeVar2 + nodeConst51 );
	let nodeConst52 = vec2<f32>( 2.0, -1.0 );
	let nodeConst53 = ( nodeConst1 + ( nodeConst52 * nodeConst3 ) );
	nodeVar23 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst53 ).x;
	nodeVar24 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst53 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst54 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst53.x, ( 1.0 - nodeConst53.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar24 ), 1.0 ) );
	let nodeConst55 = ( ( max( ( - ( nodeConst54.xyz / vec3<f32>( nodeConst54.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst56 = ( exp( ( ( ( nodeConst52.x * nodeConst52.x ) + ( nodeConst52.y * nodeConst52.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst55 * nodeConst55 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar23 * nodeConst56 ) );
	nodeVar2 = ( nodeVar2 + nodeConst56 );
	let nodeConst57 = vec2<f32>( -2.0, 0.0 );
	let nodeConst58 = ( nodeConst1 + ( nodeConst57 * nodeConst3 ) );
	nodeVar25 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst58 ).x;
	nodeVar26 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst58 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst59 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst58.x, ( 1.0 - nodeConst58.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar26 ), 1.0 ) );
	let nodeConst60 = ( ( max( ( - ( nodeConst59.xyz / vec3<f32>( nodeConst59.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst61 = ( exp( ( ( ( nodeConst57.x * nodeConst57.x ) + ( nodeConst57.y * nodeConst57.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst60 * nodeConst60 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar25 * nodeConst61 ) );
	nodeVar2 = ( nodeVar2 + nodeConst61 );
	let nodeConst62 = vec2<f32>( -1.0, 0.0 );
	let nodeConst63 = ( nodeConst1 + ( nodeConst62 * nodeConst3 ) );
	nodeVar27 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst63 ).x;
	nodeVar28 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst63 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst64 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst63.x, ( 1.0 - nodeConst63.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar28 ), 1.0 ) );
	let nodeConst65 = ( ( max( ( - ( nodeConst64.xyz / vec3<f32>( nodeConst64.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst66 = ( exp( ( ( ( nodeConst62.x * nodeConst62.x ) + ( nodeConst62.y * nodeConst62.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst65 * nodeConst65 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar27 * nodeConst66 ) );
	nodeVar2 = ( nodeVar2 + nodeConst66 );
	let nodeConst67 = vec2<f32>( 0.0, 0.0 );
	let nodeConst68 = ( nodeConst1 + ( nodeConst67 * nodeConst3 ) );
	nodeVar29 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst68 ).x;
	nodeVar30 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst68 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst69 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst68.x, ( 1.0 - nodeConst68.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar30 ), 1.0 ) );
	let nodeConst70 = ( ( max( ( - ( nodeConst69.xyz / vec3<f32>( nodeConst69.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst71 = ( exp( ( ( ( nodeConst67.x * nodeConst67.x ) + ( nodeConst67.y * nodeConst67.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst70 * nodeConst70 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar29 * nodeConst71 ) );
	nodeVar2 = ( nodeVar2 + nodeConst71 );
	let nodeConst72 = vec2<f32>( 1.0, 0.0 );
	let nodeConst73 = ( nodeConst1 + ( nodeConst72 * nodeConst3 ) );
	nodeVar31 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst73 ).x;
	nodeVar32 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst73 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst74 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst73.x, ( 1.0 - nodeConst73.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar32 ), 1.0 ) );
	let nodeConst75 = ( ( max( ( - ( nodeConst74.xyz / vec3<f32>( nodeConst74.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst76 = ( exp( ( ( ( nodeConst72.x * nodeConst72.x ) + ( nodeConst72.y * nodeConst72.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst75 * nodeConst75 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar31 * nodeConst76 ) );
	nodeVar2 = ( nodeVar2 + nodeConst76 );
	let nodeConst77 = vec2<f32>( 2.0, 0.0 );
	let nodeConst78 = ( nodeConst1 + ( nodeConst77 * nodeConst3 ) );
	nodeVar33 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst78 ).x;
	nodeVar34 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst78 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst79 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst78.x, ( 1.0 - nodeConst78.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar34 ), 1.0 ) );
	let nodeConst80 = ( ( max( ( - ( nodeConst79.xyz / vec3<f32>( nodeConst79.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst81 = ( exp( ( ( ( nodeConst77.x * nodeConst77.x ) + ( nodeConst77.y * nodeConst77.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst80 * nodeConst80 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar33 * nodeConst81 ) );
	nodeVar2 = ( nodeVar2 + nodeConst81 );
	let nodeConst82 = vec2<f32>( -2.0, 1.0 );
	let nodeConst83 = ( nodeConst1 + ( nodeConst82 * nodeConst3 ) );
	nodeVar35 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst83 ).x;
	nodeVar36 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst83 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst84 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst83.x, ( 1.0 - nodeConst83.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar36 ), 1.0 ) );
	let nodeConst85 = ( ( max( ( - ( nodeConst84.xyz / vec3<f32>( nodeConst84.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst86 = ( exp( ( ( ( nodeConst82.x * nodeConst82.x ) + ( nodeConst82.y * nodeConst82.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst85 * nodeConst85 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar35 * nodeConst86 ) );
	nodeVar2 = ( nodeVar2 + nodeConst86 );
	let nodeConst87 = vec2<f32>( -1.0, 1.0 );
	let nodeConst88 = ( nodeConst1 + ( nodeConst87 * nodeConst3 ) );
	nodeVar37 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst88 ).x;
	nodeVar38 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst88 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst89 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst88.x, ( 1.0 - nodeConst88.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar38 ), 1.0 ) );
	let nodeConst90 = ( ( max( ( - ( nodeConst89.xyz / vec3<f32>( nodeConst89.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst91 = ( exp( ( ( ( nodeConst87.x * nodeConst87.x ) + ( nodeConst87.y * nodeConst87.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst90 * nodeConst90 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar37 * nodeConst91 ) );
	nodeVar2 = ( nodeVar2 + nodeConst91 );
	let nodeConst92 = vec2<f32>( 0.0, 1.0 );
	let nodeConst93 = ( nodeConst1 + ( nodeConst92 * nodeConst3 ) );
	nodeVar39 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst93 ).x;
	nodeVar40 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst93 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst94 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst93.x, ( 1.0 - nodeConst93.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar40 ), 1.0 ) );
	let nodeConst95 = ( ( max( ( - ( nodeConst94.xyz / vec3<f32>( nodeConst94.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst96 = ( exp( ( ( ( nodeConst92.x * nodeConst92.x ) + ( nodeConst92.y * nodeConst92.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst95 * nodeConst95 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar39 * nodeConst96 ) );
	nodeVar2 = ( nodeVar2 + nodeConst96 );
	let nodeConst97 = vec2<f32>( 1.0, 1.0 );
	let nodeConst98 = ( nodeConst1 + ( nodeConst97 * nodeConst3 ) );
	nodeVar41 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst98 ).x;
	nodeVar42 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst98 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst99 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst98.x, ( 1.0 - nodeConst98.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar42 ), 1.0 ) );
	let nodeConst100 = ( ( max( ( - ( nodeConst99.xyz / vec3<f32>( nodeConst99.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst101 = ( exp( ( ( ( nodeConst97.x * nodeConst97.x ) + ( nodeConst97.y * nodeConst97.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst100 * nodeConst100 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar41 * nodeConst101 ) );
	nodeVar2 = ( nodeVar2 + nodeConst101 );
	let nodeConst102 = vec2<f32>( 2.0, 1.0 );
	let nodeConst103 = ( nodeConst1 + ( nodeConst102 * nodeConst3 ) );
	nodeVar43 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst103 ).x;
	nodeVar44 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst103 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst104 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst103.x, ( 1.0 - nodeConst103.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar44 ), 1.0 ) );
	let nodeConst105 = ( ( max( ( - ( nodeConst104.xyz / vec3<f32>( nodeConst104.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst106 = ( exp( ( ( ( nodeConst102.x * nodeConst102.x ) + ( nodeConst102.y * nodeConst102.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst105 * nodeConst105 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar43 * nodeConst106 ) );
	nodeVar2 = ( nodeVar2 + nodeConst106 );
	let nodeConst107 = vec2<f32>( -2.0, 2.0 );
	let nodeConst108 = ( nodeConst1 + ( nodeConst107 * nodeConst3 ) );
	nodeVar45 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst108 ).x;
	nodeVar46 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst108 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst109 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst108.x, ( 1.0 - nodeConst108.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar46 ), 1.0 ) );
	let nodeConst110 = ( ( max( ( - ( nodeConst109.xyz / vec3<f32>( nodeConst109.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst111 = ( exp( ( ( ( nodeConst107.x * nodeConst107.x ) + ( nodeConst107.y * nodeConst107.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst110 * nodeConst110 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar45 * nodeConst111 ) );
	nodeVar2 = ( nodeVar2 + nodeConst111 );
	let nodeConst112 = vec2<f32>( -1.0, 2.0 );
	let nodeConst113 = ( nodeConst1 + ( nodeConst112 * nodeConst3 ) );
	nodeVar47 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst113 ).x;
	nodeVar48 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst113 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst114 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst113.x, ( 1.0 - nodeConst113.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar48 ), 1.0 ) );
	let nodeConst115 = ( ( max( ( - ( nodeConst114.xyz / vec3<f32>( nodeConst114.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst116 = ( exp( ( ( ( nodeConst112.x * nodeConst112.x ) + ( nodeConst112.y * nodeConst112.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst115 * nodeConst115 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar47 * nodeConst116 ) );
	nodeVar2 = ( nodeVar2 + nodeConst116 );
	let nodeConst117 = vec2<f32>( 0.0, 2.0 );
	let nodeConst118 = ( nodeConst1 + ( nodeConst117 * nodeConst3 ) );
	nodeVar49 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst118 ).x;
	nodeVar50 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst118 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst119 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst118.x, ( 1.0 - nodeConst118.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar50 ), 1.0 ) );
	let nodeConst120 = ( ( max( ( - ( nodeConst119.xyz / vec3<f32>( nodeConst119.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst121 = ( exp( ( ( ( nodeConst117.x * nodeConst117.x ) + ( nodeConst117.y * nodeConst117.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst120 * nodeConst120 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar49 * nodeConst121 ) );
	nodeVar2 = ( nodeVar2 + nodeConst121 );
	let nodeConst122 = vec2<f32>( 1.0, 2.0 );
	let nodeConst123 = ( nodeConst1 + ( nodeConst122 * nodeConst3 ) );
	nodeVar51 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst123 ).x;
	nodeVar52 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst123 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst124 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst123.x, ( 1.0 - nodeConst123.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar52 ), 1.0 ) );
	let nodeConst125 = ( ( max( ( - ( nodeConst124.xyz / vec3<f32>( nodeConst124.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst126 = ( exp( ( ( ( nodeConst122.x * nodeConst122.x ) + ( nodeConst122.y * nodeConst122.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst125 * nodeConst125 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar51 * nodeConst126 ) );
	nodeVar2 = ( nodeVar2 + nodeConst126 );
	let nodeConst127 = vec2<f32>( 2.0, 2.0 );
	let nodeConst128 = ( nodeConst1 + ( nodeConst127 * nodeConst3 ) );
	nodeVar53 = textureSample( nodeUniform1, nodeUniform1_sampler, nodeConst128 ).x;
	nodeVar54 = textureLoad( nodeUniform6, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst128 ) * vec2<f32>( nodeVar5 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar5 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst129 = ( object.nodeUniform5 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst128.x, ( 1.0 - nodeConst128.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar54 ), 1.0 ) );
	let nodeConst130 = ( ( max( ( - ( nodeConst129.xyz / vec3<f32>( nodeConst129.w ) ).z ), 0.001 ) - nodeConst8 ) / max( nodeConst8, 0.1 ) );
	let nodeConst131 = ( exp( ( ( ( nodeConst127.x * nodeConst127.x ) + ( nodeConst127.y * nodeConst127.y ) ) * nodeConst5 ) ) * exp( ( ( nodeConst130 * nodeConst130 ) * nodeConst10 ) ) );
	nodeVar1 = ( nodeVar1 + ( nodeVar53 * nodeConst131 ) );
	nodeVar2 = ( nodeVar2 + nodeConst131 );
	let nodeConst132 = mix( nodeConst0.xyz, vec3<f32>( 1.0, 1.0, 1.0 ), ( nodeVar1 / max( nodeVar2, 0.0001 ) ) );
	let nodeConst133 = fn4( vec4<f32>( nodeConst132, clamp( vec4<f32>( nodeConst132, 1.0 ).w, 0.0, 1.0 ) ) );
	let nodeConst134 = vec4<f32>( fn50( nodeConst133.xyz, render.nodeUniform8 ), nodeConst133.w );

	// result

	output.color = fn3( vec4<f32>( fn2( nodeConst134.xyz ), nodeConst134.w ) );

	return output;

}
