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

struct nodeUniform15Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 1 ) @group( 0 )
var<uniform> nodeUniform15 : nodeUniform15Struct;

struct nodeUniform16Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 2 ) @group( 0 )
var<uniform> nodeUniform16 : nodeUniform16Struct;

struct nodeUniform17Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 3 ) @group( 0 )
var<uniform> nodeUniform17 : nodeUniform17Struct;

struct nodeUniform19Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 4 ) @group( 0 )
var<uniform> nodeUniform19 : nodeUniform19Struct;

struct nodeUniform20Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 5 ) @group( 0 )
var<uniform> nodeUniform20 : nodeUniform20Struct;

struct nodeUniform21Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 6 ) @group( 0 )
var<uniform> nodeUniform21 : nodeUniform21Struct;

struct nodeUniform22Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 7 ) @group( 0 )
var<uniform> nodeUniform22 : nodeUniform22Struct;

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
	nodeUniform14 : i32,
	nodeUniform18 : i32,
	nodeUniform10 : vec3<f32>,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform8 : vec3<f32>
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
var<private> positionViewDirection : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> dynSpotDiffuse : vec3<f32>;
var<private> dynSpotSpecular : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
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
	@location( 2 ) v_positionViewDirection : vec3<f32> ) -> OutputStruct {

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
	var nodeVar0 : vec3<f32> = v_positionView;
	let nodeConst0 = ( render.nodeUniform8 - nodeVar0 );
	let nodeConst1 = normalize( nodeConst0 );
	let nodeConst2 = ( vec3<f32>( clamp( dot( normalView, nodeConst1 ), 0.0, 1.0 ) ) * ( render.nodeUniform10 * vec3<f32>( fn54( length( nodeConst0 ), render.nodeUniform11, render.nodeUniform12 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst2 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	positionViewDirection = normalize( v_positionViewDirection );
	var nodeVar1 : vec3<f32> = positionViewDirection;
	let nodeConst3 = normalize( ( nodeConst1 + nodeVar1 ) );
	let nodeConst4 = clamp( dot( nodeVar1, nodeConst3 ), 0.0, 1.0 );
	let nodeConst5 = exp2( ( ( ( nodeConst4 * -5.55473 ) - 6.98316 ) * nodeConst4 ) );
	directSpecular = ( directSpecular + ( ( nodeConst2 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst5 ) ) ) + vec3<f32>( ( 1.0 * nodeConst5 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst3 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );

	for ( var i : i32 = 0; i < render.nodeUniform14; i ++ ) {

		irradiance = ( irradiance + mix( nodeUniform15.value[ i ].xyz, nodeUniform16.value[ i ].xyz, ( ( dot( normalWorld, nodeUniform17.value[ i ].xyz ) * 0.5 ) + 0.5 ) ) );

	}

	dynSpotDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynSpotSpecular = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < render.nodeUniform18; i ++ ) {

		nodeVar2 = ( nodeUniform19.value[ i ].xyz - nodeVar0 );
		nodeVar3 = normalize( nodeVar2 );
		nodeVar4 = ( ( nodeUniform20.value[ i ].xyz * vec3<f32>( smoothstep( nodeUniform21.value[ i ].x, nodeUniform21.value[ i ].y, dot( nodeVar3, nodeUniform22.value[ i ].xyz ) ) ) ) * vec3<f32>( fn54( length( nodeVar2 ), nodeUniform19.value[ i ].w, nodeUniform22.value[ i ].w ) ) );
		let nodeConst6 = ( vec3<f32>( clamp( dot( normalView, nodeVar3 ), 0.0, 1.0 ) ) * nodeVar4 );
		dynSpotDiffuse = ( dynSpotDiffuse + ( nodeConst6 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
		let nodeConst7 = normalize( ( nodeVar3 + nodeVar1 ) );
		let nodeConst8 = clamp( dot( nodeVar1, nodeConst7 ), 0.0, 1.0 );
		let nodeConst9 = exp2( ( ( ( nodeConst8 * -5.55473 ) - 6.98316 ) * nodeConst8 ) );
		dynSpotSpecular = ( dynSpotSpecular + ( ( nodeConst6 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst9 ) ) ) + vec3<f32>( ( 1.0 * nodeConst9 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst7 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );

	}

	directDiffuse = ( directDiffuse + dynSpotDiffuse );
	directSpecular = ( directSpecular + dynSpotSpecular );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
