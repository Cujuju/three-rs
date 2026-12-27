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
@binding( 1 ) @group( 1 ) var nodeUniform11_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform11 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform20_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform20 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform28_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform28 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform36_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform36 : texture_2d<f32>;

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
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform10 : vec3<f32>,
	nodeUniform24 : f32,
	nodeUniform25 : f32,
	nodeUniform19 : vec3<f32>,
	nodeUniform32 : f32,
	nodeUniform33 : f32,
	nodeUniform27 : vec3<f32>,
	nodeUniform40 : f32,
	nodeUniform41 : f32,
	nodeUniform35 : vec3<f32>,
	nodeUniform13 : vec3<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform15 : mat4x4<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform22 : vec3<f32>,
	nodeUniform23 : mat4x4<f32>,
	nodeUniform29 : vec3<f32>,
	nodeUniform30 : vec3<f32>,
	nodeUniform31 : mat4x4<f32>,
	nodeUniform37 : vec3<f32>,
	nodeUniform38 : vec3<f32>,
	nodeUniform39 : mat4x4<f32>,
	nodeUniform8 : vec3<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform34 : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Shininess : f32;
var<private> SpecularColor : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> nodeVar0 : f32;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn54 ( lightDistance : f32, cutoffDistance : f32, decayExponent : f32 ) -> f32 {

	var nodeVar0 : f32;


	if ( ( cutoffDistance > 0.0 ) ) {

		let nodeConst0 = ( 1.0 / max( pow( lightDistance, decayExponent ), 0.01 ) );
		let nodeConst1 = ( lightDistance / cutoffDistance );
		let nodeConst2 = clamp( ( 1.0 - ( ( ( nodeConst1 * nodeConst1 ) * nodeConst1 ) * nodeConst1 ) ), 0.0, 1.0 );
		nodeVar0 = ( nodeConst0 * ( nodeConst2 * nodeConst2 ) );

	} else {

		let nodeConst0 = ( 1.0 / max( pow( lightDistance, decayExponent ), 0.01 ) );
		nodeVar0 = nodeConst0;

	}


	return nodeVar0;

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionView : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@location( 3 ) v_positionViewDirection : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	Shininess = max( object.nodeUniform2, 0.0001 );
	SpecularColor = object.nodeUniform3;
	EmissiveColor = ( object.nodeUniform4 * vec3<f32>( object.nodeUniform5 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	let nodeConst0 = ( render.nodeUniform8 - v_positionView );
	let nodeConst1 = normalize( nodeConst0 );
	let nodeConst2 = ( vec2<f32>( 0.5 ) / vec2<f32>( textureDimensions( nodeUniform11, 0 ) ) );
	let nodeConst3 = ( render.nodeUniform15 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst4 = ( ( nodeConst3.xyz / vec3<f32>( nodeConst3.w ) ) - vec3<f32>( 0.5 ) );
	nodeVar0 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, vec2<f32>( ( ( ( ( acos( dot( nodeConst1, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform13 - render.nodeUniform14 ), 0.0 ) ).xyz ) ) ) - 0.0 ) / ( 3.141592653589793 - 0.0 ) ) * ( ( 1.0 - nodeConst2.x ) - nodeConst2.x ) ) + nodeConst2.x ), ( ( ( ( ( atan2( nodeConst4.y, nodeConst4.x ) - -3.141592653589793 ) / ( 3.141592653589793 - -3.141592653589793 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) + nodeConst2.y ) ), 0.0 ).x;
	let nodeConst5 = ( vec3<f32>( clamp( dot( normalView, nodeConst1 ), 0.0, 1.0 ) ) * ( ( render.nodeUniform10 * vec3<f32>( nodeVar0 ) ) * vec3<f32>( fn54( length( nodeConst0 ), render.nodeUniform16, render.nodeUniform17 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst5 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst6 = normalize( ( nodeConst1 + positionViewDirection ) );
	let nodeConst7 = clamp( dot( positionViewDirection, nodeConst6 ), 0.0, 1.0 );
	let nodeConst8 = exp2( ( ( ( nodeConst7 * -5.55473 ) - 6.98316 ) * nodeConst7 ) );
	directSpecular = ( directSpecular + ( ( nodeConst5 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst8 ) ) ) + vec3<f32>( ( 1.0 * nodeConst8 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst6 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	let nodeConst9 = ( render.nodeUniform18 - v_positionView );
	let nodeConst10 = normalize( nodeConst9 );
	let nodeConst11 = ( vec2<f32>( 0.5 ) / vec2<f32>( textureDimensions( nodeUniform20, 0 ) ) );
	let nodeConst12 = ( render.nodeUniform23 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst13 = ( ( nodeConst12.xyz / vec3<f32>( nodeConst12.w ) ) - vec3<f32>( 0.5 ) );
	nodeVar1 = textureSampleLevel( nodeUniform20, nodeUniform20_sampler, vec2<f32>( ( ( ( ( acos( dot( nodeConst10, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform21 - render.nodeUniform22 ), 0.0 ) ).xyz ) ) ) - 0.0 ) / ( 3.141592653589793 - 0.0 ) ) * ( ( 1.0 - nodeConst11.x ) - nodeConst11.x ) ) + nodeConst11.x ), ( ( ( ( ( atan2( nodeConst13.y, nodeConst13.x ) - -3.141592653589793 ) / ( 3.141592653589793 - -3.141592653589793 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) + nodeConst11.y ) ), 0.0 ).x;
	let nodeConst14 = ( vec3<f32>( clamp( dot( normalView, nodeConst10 ), 0.0, 1.0 ) ) * ( ( render.nodeUniform19 * vec3<f32>( nodeVar1 ) ) * vec3<f32>( fn54( length( nodeConst9 ), render.nodeUniform24, render.nodeUniform25 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst14 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	let nodeConst15 = normalize( ( nodeConst10 + positionViewDirection ) );
	let nodeConst16 = clamp( dot( positionViewDirection, nodeConst15 ), 0.0, 1.0 );
	let nodeConst17 = exp2( ( ( ( nodeConst16 * -5.55473 ) - 6.98316 ) * nodeConst16 ) );
	directSpecular = ( directSpecular + ( ( nodeConst14 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst17 ) ) ) + vec3<f32>( ( 1.0 * nodeConst17 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst15 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	let nodeConst18 = ( render.nodeUniform26 - v_positionView );
	let nodeConst19 = normalize( nodeConst18 );
	let nodeConst20 = ( vec2<f32>( 0.5 ) / vec2<f32>( textureDimensions( nodeUniform28, 0 ) ) );
	let nodeConst21 = ( render.nodeUniform31 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst22 = ( ( nodeConst21.xyz / vec3<f32>( nodeConst21.w ) ) - vec3<f32>( 0.5 ) );
	nodeVar2 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, vec2<f32>( ( ( ( ( acos( dot( nodeConst19, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform29 - render.nodeUniform30 ), 0.0 ) ).xyz ) ) ) - 0.0 ) / ( 3.141592653589793 - 0.0 ) ) * ( ( 1.0 - nodeConst20.x ) - nodeConst20.x ) ) + nodeConst20.x ), ( ( ( ( ( atan2( nodeConst22.y, nodeConst22.x ) - -3.141592653589793 ) / ( 3.141592653589793 - -3.141592653589793 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) + nodeConst20.y ) ), 0.0 ).x;
	let nodeConst23 = ( vec3<f32>( clamp( dot( normalView, nodeConst19 ), 0.0, 1.0 ) ) * ( ( render.nodeUniform27 * vec3<f32>( nodeVar2 ) ) * vec3<f32>( fn54( length( nodeConst18 ), render.nodeUniform32, render.nodeUniform33 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst23 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	let nodeConst24 = normalize( ( nodeConst19 + positionViewDirection ) );
	let nodeConst25 = clamp( dot( positionViewDirection, nodeConst24 ), 0.0, 1.0 );
	let nodeConst26 = exp2( ( ( ( nodeConst25 * -5.55473 ) - 6.98316 ) * nodeConst25 ) );
	directSpecular = ( directSpecular + ( ( nodeConst23 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst26 ) ) ) + vec3<f32>( ( 1.0 * nodeConst26 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst24 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	let nodeConst27 = ( render.nodeUniform34 - v_positionView );
	let nodeConst28 = normalize( nodeConst27 );
	let nodeConst29 = ( vec2<f32>( 0.5 ) / vec2<f32>( textureDimensions( nodeUniform36, 0 ) ) );
	let nodeConst30 = ( render.nodeUniform39 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst31 = ( ( nodeConst30.xyz / vec3<f32>( nodeConst30.w ) ) - vec3<f32>( 0.5 ) );
	nodeVar3 = textureSampleLevel( nodeUniform36, nodeUniform36_sampler, vec2<f32>( ( ( ( ( acos( dot( nodeConst28, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform37 - render.nodeUniform38 ), 0.0 ) ).xyz ) ) ) - 0.0 ) / ( 3.141592653589793 - 0.0 ) ) * ( ( 1.0 - nodeConst29.x ) - nodeConst29.x ) ) + nodeConst29.x ), ( ( ( ( ( atan2( nodeConst31.y, nodeConst31.x ) - -3.141592653589793 ) / ( 3.141592653589793 - -3.141592653589793 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) + nodeConst29.y ) ), 0.0 ).x;
	let nodeConst32 = ( vec3<f32>( clamp( dot( normalView, nodeConst28 ), 0.0, 1.0 ) ) * ( ( render.nodeUniform35 * vec3<f32>( nodeVar3 ) ) * vec3<f32>( fn54( length( nodeConst27 ), render.nodeUniform40, render.nodeUniform41 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst32 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	let nodeConst33 = normalize( ( nodeConst28 + positionViewDirection ) );
	let nodeConst34 = clamp( dot( positionViewDirection, nodeConst33 ), 0.0, 1.0 );
	let nodeConst35 = exp2( ( ( ( nodeConst34 * -5.55473 ) - 6.98316 ) * nodeConst34 ) );
	directSpecular = ( directSpecular + ( ( nodeConst32 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst35 ) ) ) + vec3<f32>( ( 1.0 * nodeConst35 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst33 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
