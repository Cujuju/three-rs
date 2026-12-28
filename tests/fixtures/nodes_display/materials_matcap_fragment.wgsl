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
@binding( 1 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform7_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform7 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform3 : mat3x3<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : mat3x3<f32>,
	nodeUniform8 : mat3x3<f32>,
	nodeUniform9 : vec2<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> nodeVar0 : f32;
var<private> tangentViewFrame : vec3<f32>;
var<private> NORMAL_tangentView : vec3<f32>;
var<private> bitangentViewFrame : vec3<f32>;
var<private> NORMAL_bitangentView : vec3<f32>;
var<private> NORMAL_TBNViewMatrix : mat3x3<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> normalView : vec3<f32>;
var<private> matcapUV : vec2<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionViewDirection : vec3<f32>,
	@location( 1 ) v_positionView : vec3<f32>,
	@location( 2 ) v_normalViewGeometry : vec3<f32>,
	@location( 3 ) nodeVarying5 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst0 = normalize( vec3<f32>( positionViewDirection.z, 0.0, ( - positionViewDirection.x ) ) );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	let nodeConst1 = cross( - dpdy( v_positionView ), NORMAL_normalView );
	let nodeConst2 = dpdx( nodeVarying5 );
	let nodeConst3 = cross( NORMAL_normalView, dpdx( v_positionView ) );
	let nodeConst4 = - dpdy( nodeVarying5 );
	let nodeConst5 = ( ( nodeConst1 * vec3<f32>( nodeConst2.x ) ) + ( nodeConst3 * vec3<f32>( nodeConst4.x ) ) );
	let nodeConst6 = ( ( nodeConst1 * vec3<f32>( nodeConst2.y ) ) + ( nodeConst3 * vec3<f32>( nodeConst4.y ) ) );
	let nodeConst7 = max( dot( nodeConst5, nodeConst5 ), dot( nodeConst6, nodeConst6 ) );

	if ( ( nodeConst7 == 0.0 ) ) {

		nodeVar0 = 0.0;

	} else {

		nodeVar0 = inverseSqrt( nodeConst7 );

	}

	tangentViewFrame = ( nodeConst5 * vec3<f32>( nodeVar0 ) );
	NORMAL_tangentView = tangentViewFrame;
	bitangentViewFrame = ( nodeConst6 * vec3<f32>( nodeVar0 ) );
	NORMAL_bitangentView = bitangentViewFrame;
	NORMAL_TBNViewMatrix = mat3x3<f32>( NORMAL_tangentView, NORMAL_bitangentView, NORMAL_normalView );
	nodeVar1 = textureSample( nodeUniform7, nodeUniform7_sampler, ( object.nodeUniform8 * vec3<f32>( nodeVarying5, 1.0 ) ).xy );
	let nodeConst8 = ( ( nodeVar1 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) );
	normalView = normalize( ( NORMAL_TBNViewMatrix * vec3<f32>( ( nodeConst8.xy * object.nodeUniform9 ), nodeConst8.z ) ) );
	matcapUV = ( ( vec2<f32>( dot( nodeConst0, normalView ), dot( cross( positionViewDirection, nodeConst0 ), normalView ) ) * vec2<f32>( 0.495 ) ) + vec2<f32>( 0.5 ) );
	nodeVar2 = textureSample( nodeUniform2, nodeUniform2_sampler, ( object.nodeUniform3 * vec3<f32>( matcapUV, 1.0 ) ).xy );
	nodeVar3 = ( DiffuseColor.xyz * nodeVar2.xyz );
	DiffuseColor.x = nodeVar3[ 0 ];
	DiffuseColor.y = nodeVar3[ 1 ];
	DiffuseColor.z = nodeVar3[ 2 ];

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
