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
@binding( 1 ) @group( 1 ) var nodeUniform19_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform19 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : f32,
	nodeUniform7 : mat3x3<f32>,
	nodeUniform9 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform11 : vec3<f32>,
	nodeUniform8 : vec3<f32>,
	nodeUniform15 : vec3<f32>,
	nodeUniform16 : vec3<f32>,
	nodeUniform10 : mat4x4<f32>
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
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : f32;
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
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	let nodeConst0 = ( render.nodeUniform8 - v_positionView );
	let nodeConst1 = normalize( nodeConst0 );
	let nodeConst2 = ( render.nodeUniform10 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst3 = ( nodeConst2.xyz / vec3<f32>( nodeConst2.w ) );

	if ( all( ( abs( ( ( nodeConst3 * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ) ) < vec3<f32>( 1.0 ) ) ) ) {


		if ( ( render.nodeUniform17 > 0.0 ) ) {

			let nodeConst4 = length( nodeConst0 );
			let nodeConst5 = ( nodeConst4 / render.nodeUniform17 );
			let nodeConst6 = clamp( ( 1.0 - ( ( ( nodeConst5 * nodeConst5 ) * nodeConst5 ) * nodeConst5 ) ), 0.0, 1.0 );
			nodeVar1 = ( ( 1.0 / max( pow( nodeConst4, render.nodeUniform18 ), 0.01 ) ) * ( nodeConst6 * nodeConst6 ) );

		} else {

			nodeVar1 = ( 1.0 / max( pow( length( nodeConst0 ), render.nodeUniform18 ), 0.01 ) );

		}

		nodeVar2 = textureSample( nodeUniform19, nodeUniform19_sampler, nodeConst3.xy );
		nodeVar0 = ( vec4<f32>( ( ( render.nodeUniform11 * vec3<f32>( smoothstep( render.nodeUniform12, render.nodeUniform13, dot( nodeConst1, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform15 - render.nodeUniform16 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( nodeVar1 ) ), 1.0 ) * nodeVar2 );

	} else {


		if ( ( render.nodeUniform17 > 0.0 ) ) {

			let nodeConst7 = length( nodeConst0 );
			let nodeConst8 = ( nodeConst7 / render.nodeUniform17 );
			let nodeConst9 = clamp( ( 1.0 - ( ( ( nodeConst8 * nodeConst8 ) * nodeConst8 ) * nodeConst8 ) ), 0.0, 1.0 );
			nodeVar3 = ( ( 1.0 / max( pow( nodeConst7, render.nodeUniform18 ), 0.01 ) ) * ( nodeConst9 * nodeConst9 ) );

		} else {

			nodeVar3 = ( 1.0 / max( pow( length( nodeConst0 ), render.nodeUniform18 ), 0.01 ) );

		}

		nodeVar0 = vec4<f32>( ( ( render.nodeUniform11 * vec3<f32>( smoothstep( render.nodeUniform12, render.nodeUniform13, dot( nodeConst1, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform15 - render.nodeUniform16 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( nodeVar3 ) ), 1.0 );

	}

	let nodeConst10 = ( vec4<f32>( clamp( dot( normalView, nodeConst1 ), 0.0, 1.0 ) ) * nodeVar0 );
	directDiffuse = ( vec4<f32>( directDiffuse, 1.0 ) + ( nodeConst10 * vec4<f32>( ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ), 1.0 ) ) ).xyz;
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst11 = normalize( ( nodeConst1 + positionViewDirection ) );
	let nodeConst12 = clamp( dot( positionViewDirection, nodeConst11 ), 0.0, 1.0 );
	let nodeConst13 = exp2( ( ( ( nodeConst12 * -5.55473 ) - 6.98316 ) * nodeConst12 ) );
	directSpecular = ( vec4<f32>( directSpecular, 1.0 ) + ( ( nodeConst10 * vec4<f32>( ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst13 ) ) ) + vec3<f32>( ( 1.0 * nodeConst13 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst11 ), 0.0, 1.0 ), Shininess ) ) ) ), 1.0 ) ) * vec4<f32>( 1.0 ) ) ).xyz;
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( irradiance, 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	ambientOcclusion = 1.0;
	indirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst14 = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst14;

	// result

	output.color = nodeConst14;

	return output;

}
