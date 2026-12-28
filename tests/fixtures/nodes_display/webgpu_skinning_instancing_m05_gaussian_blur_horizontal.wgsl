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
@binding( 3 ) @group( 0 ) var nodeUniform3 : texture_depth_multisampled_2d;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform4 : vec2<f32>
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec2<u32>;
var<private> nodeVar4 : vec2<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec2<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec2<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec2<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec2<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : vec4<f32>;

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

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, nodeVarying0 );
	nodeVar1 = ( nodeVar0 * vec4<f32>( 0.10924730377444448 ) );
	nodeVar3 = textureDimensions( nodeUniform3 );
	nodeVar2 = textureLoad( nodeUniform3, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar3 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar3 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst0 = ( ( vec2<f32>( ( ( clamp( ( ( ( ( ( ( object.nodeUniform1 * object.nodeUniform2 ) / ( ( ( object.nodeUniform2 - object.nodeUniform1 ) * nodeVar2 ) - object.nodeUniform2 ) ) + object.nodeUniform1 ) / ( object.nodeUniform1 - object.nodeUniform2 ) ) - 0.15 ) / ( 0.3 - 0.15 ) ), 0.0, 1.0 ) * ( 1.0 - 0.0 ) ) + 0.0 ) ) * vec2<f32>( 1.0, 0.0 ) ) * object.nodeUniform4 );
	nodeVar4 = ( nodeConst0 * vec2<f32>( 1.0 ) );
	nodeVar5 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar4 ) );
	nodeVar6 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar4 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar5 + nodeVar6 ) * vec4<f32>( 0.10525900968602987 ) ) );
	nodeVar7 = ( nodeConst0 * vec2<f32>( 2.0 ) );
	nodeVar8 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar7 ) );
	nodeVar9 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar7 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar8 + nodeVar9 ) * vec4<f32>( 0.09414666419084379 ) ) );
	nodeVar10 = ( nodeConst0 * vec2<f32>( 3.0 ) );
	nodeVar11 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar10 ) );
	nodeVar12 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar10 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar11 + nodeVar12 ) * vec4<f32>( 0.0781713655032425 ) ) );
	nodeVar13 = ( nodeConst0 * vec2<f32>( 4.0 ) );
	nodeVar14 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar13 ) );
	nodeVar15 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar13 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar14 + nodeVar15 ) * vec4<f32>( 0.06025423328818032 ) ) );
	nodeVar16 = ( nodeConst0 * vec2<f32>( 5.0 ) );
	nodeVar17 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar16 ) );
	nodeVar18 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar16 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar17 + nodeVar18 ) * vec4<f32>( 0.04311461730179377 ) ) );
	nodeVar19 = ( nodeConst0 * vec2<f32>( 6.0 ) );
	nodeVar20 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar19 ) );
	nodeVar21 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar19 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar20 + nodeVar21 ) * vec4<f32>( 0.028639050226339946 ) ) );
	nodeVar22 = ( nodeConst0 * vec2<f32>( 7.0 ) );
	nodeVar23 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar22 ) );
	nodeVar24 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar22 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar23 + nodeVar24 ) * vec4<f32>( 0.017659963081781176 ) ) );
	nodeVar25 = ( nodeConst0 * vec2<f32>( 8.0 ) );
	nodeVar26 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar25 ) );
	nodeVar27 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar25 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar26 + nodeVar27 ) * vec4<f32>( 0.010109229970567757 ) ) );
	nodeVar28 = ( nodeConst0 * vec2<f32>( 9.0 ) );
	nodeVar29 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar28 ) );
	nodeVar30 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar28 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar29 + nodeVar30 ) * vec4<f32>( 0.005372092299194051 ) ) );
	nodeVar31 = ( nodeConst0 * vec2<f32>( 10.0 ) );
	nodeVar32 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar31 ) );
	nodeVar33 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar31 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar32 + nodeVar33 ) * vec4<f32>( 0.0026501225648045356 ) ) );

	// result

	output.color = nodeVar1;

	return output;

}
