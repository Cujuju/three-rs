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
@binding( 1 ) @group( 1 ) var nodeUniform15_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform15 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : f32,
	nodeUniform7 : mat4x4<f32>,
	nodeUniform10 : mat3x3<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform8 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform12 : vec3<f32>,
	nodeUniform11 : vec3<f32>,
	nodeUniform6 : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Shininess : f32;
var<private> SpecularColor : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : f32;
var<private> directSpecular : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_positionWorld : vec3<f32>,
	@location( 2 ) v_positionViewDirection : vec3<f32>,
	@location( 3 ) v_normalViewGeometry : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	Shininess = max( object.nodeUniform2, 0.0001 );
	SpecularColor = object.nodeUniform3;
	EmissiveColor = ( object.nodeUniform4 * vec3<f32>( object.nodeUniform5 ) );
	var nodeVar0 : f32 = 0.0;
	let nodeConst0 = ( render.nodeUniform6 * vec4<f32>( v_positionWorld, 1.0 ) );

	if ( ( nodeConst0.w > 0.0 ) ) {

		let nodeConst1 = ( abs( ( ( nodeConst0.xyz / vec3<f32>( nodeConst0.w ) ).xy - vec2<f32>( 0.5, 0.5 ) ) ) - vec2<f32>( 0.5, 0.5 ) );
		nodeVar0 = clamp( ( ( ( length( max( nodeConst1, vec2<f32>( 0.0 ) ) ) + min( max( nodeConst1.x, nodeConst1.y ), 0.0 ) ) * -2.0 ) * ( -1.0 / ( ( 1.0 - acos( render.nodeUniform8 ) ) - 1.0 ) ) ), 0.0, 1.0 );
		

	}

	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	let nodeConst2 = ( render.nodeUniform11 - v_positionView );
	let nodeConst3 = normalize( nodeConst2 );
	let nodeConst4 = ( render.nodeUniform6 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst5 = ( nodeConst4.xyz / vec3<f32>( nodeConst4.w ) );

	if ( all( ( abs( ( ( nodeConst5 * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ) ) < vec3<f32>( 1.0 ) ) ) ) {


		if ( ( render.nodeUniform13 > 0.0 ) ) {

			let nodeConst6 = length( nodeConst2 );
			let nodeConst7 = ( nodeConst6 / render.nodeUniform13 );
			let nodeConst8 = clamp( ( 1.0 - ( ( ( nodeConst7 * nodeConst7 ) * nodeConst7 ) * nodeConst7 ) ), 0.0, 1.0 );
			nodeVar2 = ( ( 1.0 / max( pow( nodeConst6, render.nodeUniform14 ), 0.01 ) ) * ( nodeConst8 * nodeConst8 ) );

		} else {

			nodeVar2 = ( 1.0 / max( pow( length( nodeConst2 ), render.nodeUniform14 ), 0.01 ) );

		}

		nodeVar3 = textureSample( nodeUniform15, nodeUniform15_sampler, nodeConst5.xy );
		nodeVar1 = ( vec4<f32>( ( ( render.nodeUniform12 * vec3<f32>( nodeVar0 ) ) * vec3<f32>( nodeVar2 ) ), 1.0 ) * nodeVar3 );

	} else {


		if ( ( render.nodeUniform13 > 0.0 ) ) {

			let nodeConst9 = length( nodeConst2 );
			let nodeConst10 = ( nodeConst9 / render.nodeUniform13 );
			let nodeConst11 = clamp( ( 1.0 - ( ( ( nodeConst10 * nodeConst10 ) * nodeConst10 ) * nodeConst10 ) ), 0.0, 1.0 );
			nodeVar4 = ( ( 1.0 / max( pow( nodeConst9, render.nodeUniform14 ), 0.01 ) ) * ( nodeConst11 * nodeConst11 ) );

		} else {

			nodeVar4 = ( 1.0 / max( pow( length( nodeConst2 ), render.nodeUniform14 ), 0.01 ) );

		}

		nodeVar1 = vec4<f32>( ( ( render.nodeUniform12 * vec3<f32>( nodeVar0 ) ) * vec3<f32>( nodeVar4 ) ), 1.0 );

	}

	let nodeConst12 = ( vec4<f32>( clamp( dot( normalView, nodeConst3 ), 0.0, 1.0 ) ) * nodeVar1 );
	directDiffuse = ( vec4<f32>( directDiffuse, 1.0 ) + ( nodeConst12 * vec4<f32>( ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ), 1.0 ) ) ).xyz;
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst13 = normalize( ( nodeConst3 + positionViewDirection ) );
	let nodeConst14 = clamp( dot( positionViewDirection, nodeConst13 ), 0.0, 1.0 );
	let nodeConst15 = exp2( ( ( ( nodeConst14 * -5.55473 ) - 6.98316 ) * nodeConst14 ) );
	directSpecular = ( vec4<f32>( directSpecular, 1.0 ) + ( ( nodeConst12 * vec4<f32>( ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst15 ) ) ) + vec3<f32>( ( 1.0 * nodeConst15 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst13 ), 0.0, 1.0 ), Shininess ) ) ) ), 1.0 ) ) * vec4<f32>( 1.0 ) ) ).xyz;
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( irradiance, 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	ambientOcclusion = 1.0;
	indirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst16 = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst16;

	// result

	output.color = nodeConst16;

	return output;

}
