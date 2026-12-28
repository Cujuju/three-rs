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
@binding( 1 ) @group( 1 ) var nodeUniform3_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform3 : texture_3d<f32>;

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform2 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform11 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec3<f32>;

// codes
fn fn142 ( orig : vec3<f32>, dir : vec3<f32> ) -> vec2<f32> {

	

	let nodeConst0 = ( vec3<f32>( 1.0 ) / dir );
	let nodeConst1 = ( ( vec3<f32>( -0.5, -0.5, -0.5 ) - orig ) * nodeConst0 );
	let nodeConst2 = ( ( vec3<f32>( 0.5, 0.5, 0.5 ) - orig ) * nodeConst0 );
	let nodeConst3 = min( nodeConst1, nodeConst2 );
	let nodeConst4 = max( nodeConst1, nodeConst2 );

	return vec2<f32>( max( nodeConst3.x, max( nodeConst3.y, nodeConst3.z ) ), min( nodeConst4.x, min( nodeConst4.y, nodeConst4.z ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec3<f32>,
	@location( 1 ) nodeVarying1 : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	let nodeConst0 = normalize( nodeVarying1 );
	nodeVar1 = fn142( nodeVarying0, nodeConst0 );

	if ( ( nodeVar1.x > nodeVar1.y ) ) {

		discard;
		

	}

	nodeVar1 = vec2<f32>( max( nodeVar1.x, 0.0 ), nodeVar1.y );
	nodeVar2 = ( vec3<f32>( 1.0 ) / abs( nodeConst0 ) );
	nodeVar3 = min( nodeVar2.x, min( nodeVar2.y, nodeVar2.z ) );
	nodeVar3 = ( nodeVar3 / object.nodeUniform2 );
	nodeVar4 = ( nodeVarying0 + ( vec3<f32>( nodeVar1.x ) * nodeConst0 ) );

	for ( var i : f32 = nodeVar1.x; i < nodeVar1.y; i += nodeVar3 ) {

		nodeVar5 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeVar4 + vec3<f32>( 0.5 ) ), 0.0 );
		nodeVar6 = nodeVar5.x;
		nodeVar6 = ( smoothstep( ( object.nodeUniform4 - object.nodeUniform5 ), ( object.nodeUniform4 + object.nodeUniform5 ), nodeVar6 ) * object.nodeUniform6 );
		nodeVar7 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeVar4 + vec3<f32>( -0.01, -0.01, -0.01 ) ), 0.0 );
		nodeVar8 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeVar4 + vec3<f32>( 0.01, 0.01, 0.01 ) ), 0.0 );
		nodeVar9 = ( nodeVar0.xyz + vec3<f32>( ( ( ( 1.0 - nodeVar0.w ) * nodeVar6 ) * ( ( ( ( nodeVar7.x - nodeVar8.x ) * 4.0 ) + ( ( nodeVar4.x + nodeVar4.y ) * 0.5 ) ) + 0.3 ) ) ) );
		nodeVar0.x = nodeVar9[ 0 ];
		nodeVar0.y = nodeVar9[ 1 ];
		nodeVar0.z = nodeVar9[ 2 ];
		nodeVar0.w = ( nodeVar0.w + ( ( 1.0 - nodeVar0.w ) * nodeVar6 ) );

		if ( ( nodeVar0.w >= 0.95 ) ) {

			break;
			

		}

		nodeVar4 = ( nodeVar4 + ( nodeConst0 * vec3<f32>( nodeVar3 ) ) );

	}

	DiffuseColor = vec4<f32>( ( nodeVar0.xyz + object.nodeUniform7 ), nodeVar0.w );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform8 );

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
