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

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : f32;

// codes


@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec2<i32>( i32( floor( ( nodeVarying0.x * f32( textureDimensions( nodeUniform0, 0 ).x ) ) ) ), i32( floor( ( nodeVarying0.y * f32( textureDimensions( nodeUniform0, 0 ).y ) ) ) ) );
	const nodeConst1 = exp2( ( - 0.2 ) );
	nodeVar0 = textureLoad( nodeUniform0, ( nodeConst0 + vec2<i32>( 0, -1 ) ), u32( 0u ) );
	let nodeConst2 = nodeVar0;
	nodeVar1 = textureLoad( nodeUniform0, ( nodeConst0 + vec2<i32>( -1, 0 ) ), u32( 0u ) );
	let nodeConst3 = nodeVar1;
	nodeVar2 = textureLoad( nodeUniform0, ( nodeConst0 + vec2<i32>( 1, 0 ) ), u32( 0u ) );
	let nodeConst4 = nodeVar2;
	nodeVar3 = textureLoad( nodeUniform0, ( nodeConst0 + vec2<i32>( 0, 1 ) ), u32( 0u ) );
	let nodeConst5 = nodeVar3;
	let nodeConst6 = min( min( nodeConst2.xyz, nodeConst3.xyz ), min( nodeConst4.xyz, nodeConst5.xyz ) );
	let nodeConst7 = max( max( nodeConst2.xyz, nodeConst3.xyz ), max( nodeConst4.xyz, nodeConst5.xyz ) );
	const nodeConst8 = 0.1875;
	nodeVar4 = textureLoad( nodeUniform0, nodeConst0, u32( 0u ) );
	let nodeConst9 = nodeVar4;
	let nodeConst10 = ( min( nodeConst6, nodeConst9.xyz ) / ( nodeConst7 * vec3<f32>( 4.0 ) ) );
	let nodeConst11 = ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - max( nodeConst7, nodeConst9.xyz ) ) / ( ( nodeConst6 * vec3<f32>( 4.0 ) ) - vec3<f32>( 4.0 ) ) );
	let nodeConst12 = max( ( - nodeConst10 ), nodeConst11 );
	let nodeConst13 = ( max( ( - nodeConst8 ), min( max( nodeConst12.x, max( nodeConst12.y, nodeConst12.z ) ), 0.0 ) ) * nodeConst1 );
	let nodeConst14 = ( nodeConst2.y + ( ( nodeConst2.z + nodeConst2.x ) * 0.5 ) );
	let nodeConst15 = ( nodeConst3.y + ( ( nodeConst3.z + nodeConst3.x ) * 0.5 ) );
	let nodeConst16 = ( nodeConst4.y + ( ( nodeConst4.z + nodeConst4.x ) * 0.5 ) );
	let nodeConst17 = ( nodeConst5.y + ( ( nodeConst5.z + nodeConst5.x ) * 0.5 ) );
	let nodeConst18 = ( nodeConst9.y + ( ( nodeConst9.z + nodeConst9.x ) * 0.5 ) );
	let nodeConst19 = ( ( ( ( ( nodeConst14 + nodeConst15 ) + nodeConst16 ) + nodeConst17 ) * 0.25 ) - nodeConst18 );
	let nodeConst20 = ( max( max( nodeConst14, nodeConst15 ), max( nodeConst18, max( nodeConst16, nodeConst17 ) ) ) - min( min( nodeConst14, nodeConst15 ), min( nodeConst18, min( nodeConst16, nodeConst17 ) ) ) );
	let nodeConst21 = ( 1.0 - ( clamp( ( abs( nodeConst19 ) / max( nodeConst20, 0.0000152587890625 ) ), 0.0, 1.0 ) * 0.5 ) );

	if ( ( false == true ) ) {

		nodeVar5 = ( nodeConst13 * nodeConst21 );

	} else {

		nodeVar5 = nodeConst13;

	}

	let nodeConst22 = nodeVar5;
	let nodeConst23 = ( ( ( ( ( ( nodeConst2.xyz + nodeConst3.xyz ) + nodeConst4.xyz ) + nodeConst5.xyz ) * vec3<f32>( nodeConst22 ) ) + nodeConst9.xyz ) / vec3<f32>( ( ( nodeConst22 * 4.0 ) + 1.0 ) ) );

	// result

	output.color = vec4<f32>( nodeConst23, nodeConst9.w );

	return output;

}
