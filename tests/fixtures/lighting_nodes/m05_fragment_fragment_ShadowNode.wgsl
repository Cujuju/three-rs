// Three.js r187dev - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: vec4<f32>
};
var<private> output : OutputStruct;

// uniforms
@binding( 0 ) @group( 1 ) var nodeUniform7_sampler : sampler_comparison;
@binding( 1 ) @group( 1 ) var nodeUniform7 : texture_depth_2d;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform5 : f32,
	nodeUniform6 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : vec2<f32>,
	nodeUniform10 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform3 : mat3x3<f32>,
	nodeUniform11 : f32
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> nodeVar0 : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> Output : vec4<f32>;

// codes
fn interleavedGradientNoise ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn vogelDiskSample ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

}




@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	shadowPositionWorld = v_positionWorld;
	normalViewGeometry = normalize( v_normalViewGeometry );
	normalView = normalViewGeometry;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst0 = ( render.nodeUniform1 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform5 ) ) ), 1.0 ) );
	let nodeConst1 = ( nodeConst0.xyz / vec3<f32>( nodeConst0.w ) );
	let nodeConst2 = vec3<f32>( nodeConst1.x, ( 1.0 - nodeConst1.y ), ( nodeConst1.z + render.nodeUniform6 ) );

	if ( ( ( ( ( ( nodeConst2.x >= 0.0 ) && ( nodeConst2.x <= 1.0 ) ) && ( nodeConst2.y >= 0.0 ) ) && ( nodeConst2.y <= 1.0 ) ) && ( nodeConst2.z <= 1.0 ) ) ) {

		let nodeConst3 = ( interleavedGradientNoise( fragCoord.xy ) * 6.28318530718 );
		let nodeConst4 = ( render.nodeUniform8 * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform9 ).x );
		let nodeConst5 = ( nodeConst2.xy + ( vogelDiskSample( 0, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar1 = textureSampleCompare( nodeUniform7, nodeUniform7_sampler, nodeConst5, nodeConst2.z );
		let nodeConst6 = ( nodeConst2.xy + ( vogelDiskSample( 1, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar2 = textureSampleCompare( nodeUniform7, nodeUniform7_sampler, nodeConst6, nodeConst2.z );
		let nodeConst7 = ( nodeConst2.xy + ( vogelDiskSample( 2, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar3 = textureSampleCompare( nodeUniform7, nodeUniform7_sampler, nodeConst7, nodeConst2.z );
		let nodeConst8 = ( nodeConst2.xy + ( vogelDiskSample( 3, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar4 = textureSampleCompare( nodeUniform7, nodeUniform7_sampler, nodeConst8, nodeConst2.z );
		let nodeConst9 = ( nodeConst2.xy + ( vogelDiskSample( 4, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar5 = textureSampleCompare( nodeUniform7, nodeUniform7_sampler, nodeConst9, nodeConst2.z );
		nodeVar0 = ( ( ( ( ( nodeVar1 + nodeVar2 ) + nodeVar3 ) + nodeVar4 ) + nodeVar5 ) * 0.2 );

	} else {

		nodeVar0 = 1.0;

	}

	nodeVar6 = mix( 1.0, nodeVar0, render.nodeUniform10 );
	DiffuseColor = vec4<f32>( vec3<f32>( nodeVar6 ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform11 );
	DiffuseColor.w = 1.0;
	let nodeConst10 = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst10;

	// result

	output.color = nodeConst10;

	return output;

}
