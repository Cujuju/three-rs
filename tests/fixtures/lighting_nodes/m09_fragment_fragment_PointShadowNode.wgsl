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
@binding( 0 ) @group( 1 ) var nodeUniform9_sampler : sampler_comparison;
@binding( 1 ) @group( 1 ) var nodeUniform9 : texture_depth_cube;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform7 : f32,
	nodeUniform6 : f32,
	nodeUniform5 : f32,
	nodeUniform8 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : vec2<f32>,
	nodeUniform12 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform3 : mat3x3<f32>,
	nodeUniform13 : f32
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar0 : f32;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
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
	let nodeConst0 = ( render.nodeUniform1 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform5 ) ) ), 1.0 ) ).xyz;
	let nodeConst1 = abs( nodeConst0 );
	nodeVar0 = 1.0;
	let nodeConst2 = max( max( nodeConst1.x, nodeConst1.y ), nodeConst1.z );

	if ( ( ( ( nodeConst2 - render.nodeUniform6 ) <= 0.0 ) && ( ( nodeConst2 - render.nodeUniform7 ) >= 0.0 ) ) ) {

		let nodeConst3 = ( - nodeConst2 );
		var nodeVar1 : f32 = ( ( ( render.nodeUniform7 + nodeConst3 ) * render.nodeUniform6 ) / ( ( render.nodeUniform6 - render.nodeUniform7 ) * nodeConst3 ) );
		nodeVar1 = ( nodeVar1 + render.nodeUniform8 );
		let nodeConst4 = normalize( nodeConst0 );
		let nodeConst5 = abs( nodeConst4 );

		if ( ( nodeConst5.x > nodeConst5.z ) ) {

			nodeVar2 = vec3<f32>( 0.0, 1.0, 0.0 );

		} else {

			nodeVar2 = vec3<f32>( 1.0, 0.0, 0.0 );

		}

		let nodeConst6 = normalize( cross( nodeConst4, nodeVar2 ) );
		let nodeConst7 = ( interleavedGradientNoise( fragCoord.xy ) * 6.28318530718 );
		let nodeConst8 = vogelDiskSample( 0, 5, nodeConst7 );
		let nodeConst9 = cross( nodeConst4, nodeConst6 );
		let nodeConst10 = ( render.nodeUniform10 / render.nodeUniform11.x );
		let nodeConst11 = ( nodeConst4 + ( ( ( nodeConst6 * vec3<f32>( nodeConst8.x ) ) + ( nodeConst9 * vec3<f32>( nodeConst8.y ) ) ) * vec3<f32>( nodeConst10 ) ) );
		nodeVar3 = textureSampleCompare( nodeUniform9, nodeUniform9_sampler, vec3<f32>( nodeConst11.x, ( - nodeConst11.y ), nodeConst11.z ), nodeVar1 );
		let nodeConst12 = vogelDiskSample( 1, 5, nodeConst7 );
		let nodeConst13 = ( nodeConst4 + ( ( ( nodeConst6 * vec3<f32>( nodeConst12.x ) ) + ( nodeConst9 * vec3<f32>( nodeConst12.y ) ) ) * vec3<f32>( nodeConst10 ) ) );
		nodeVar4 = textureSampleCompare( nodeUniform9, nodeUniform9_sampler, vec3<f32>( nodeConst13.x, ( - nodeConst13.y ), nodeConst13.z ), nodeVar1 );
		let nodeConst14 = vogelDiskSample( 2, 5, nodeConst7 );
		let nodeConst15 = ( nodeConst4 + ( ( ( nodeConst6 * vec3<f32>( nodeConst14.x ) ) + ( nodeConst9 * vec3<f32>( nodeConst14.y ) ) ) * vec3<f32>( nodeConst10 ) ) );
		nodeVar5 = textureSampleCompare( nodeUniform9, nodeUniform9_sampler, vec3<f32>( nodeConst15.x, ( - nodeConst15.y ), nodeConst15.z ), nodeVar1 );
		let nodeConst16 = vogelDiskSample( 3, 5, nodeConst7 );
		let nodeConst17 = ( nodeConst4 + ( ( ( nodeConst6 * vec3<f32>( nodeConst16.x ) ) + ( nodeConst9 * vec3<f32>( nodeConst16.y ) ) ) * vec3<f32>( nodeConst10 ) ) );
		nodeVar6 = textureSampleCompare( nodeUniform9, nodeUniform9_sampler, vec3<f32>( nodeConst17.x, ( - nodeConst17.y ), nodeConst17.z ), nodeVar1 );
		let nodeConst18 = vogelDiskSample( 4, 5, nodeConst7 );
		let nodeConst19 = ( nodeConst4 + ( ( ( nodeConst6 * vec3<f32>( nodeConst18.x ) ) + ( nodeConst9 * vec3<f32>( nodeConst18.y ) ) ) * vec3<f32>( nodeConst10 ) ) );
		nodeVar7 = textureSampleCompare( nodeUniform9, nodeUniform9_sampler, vec3<f32>( nodeConst19.x, ( - nodeConst19.y ), nodeConst19.z ), nodeVar1 );
		nodeVar0 = ( ( ( ( ( nodeVar3 + nodeVar4 ) + nodeVar5 ) + nodeVar6 ) + nodeVar7 ) * 0.2 );
		

	}

	nodeVar8 = mix( 1.0, nodeVar0, render.nodeUniform12 );
	DiffuseColor = vec4<f32>( vec3<f32>( nodeVar8 ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform13 );
	DiffuseColor.w = 1.0;
	let nodeConst20 = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst20;

	// result

	output.color = nodeConst20;

	return output;

}
