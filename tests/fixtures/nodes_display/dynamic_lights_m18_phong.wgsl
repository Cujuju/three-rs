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

struct nodeUniform10Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 1 ) @group( 0 )
var<uniform> nodeUniform10 : nodeUniform10Struct;

struct nodeUniform11Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 2 ) @group( 0 )
var<uniform> nodeUniform11 : nodeUniform11Struct;

struct nodeUniform14Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 3 ) @group( 0 )
var<uniform> nodeUniform14 : nodeUniform14Struct;

struct nodeUniform15Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 4 ) @group( 0 )
var<uniform> nodeUniform15 : nodeUniform15Struct;

struct nodeUniform16Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 5 ) @group( 0 )
var<uniform> nodeUniform16 : nodeUniform16Struct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : f32,
	nodeUniform7 : mat3x3<f32>,
	nodeUniform8 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform9 : i32,
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : i32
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
var<private> dynDirectionalDiffuse : vec3<f32>;
var<private> dynDirectionalSpecular : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> dynPointDiffuse : vec3<f32>;
var<private> dynPointSpecular : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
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
	dynDirectionalDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynDirectionalSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	var nodeVar0 : vec3<f32> = positionViewDirection;

	for ( var i : i32 = 0; i < render.nodeUniform9; i ++ ) {

		nodeVar1 = nodeUniform10.value[ i ].xyz;
		nodeVar2 = normalize( nodeUniform11.value[ i ].xyz );
		let nodeConst0 = ( vec3<f32>( clamp( dot( normalView, nodeVar2 ), 0.0, 1.0 ) ) * nodeVar1 );
		dynDirectionalDiffuse = ( dynDirectionalDiffuse + ( nodeConst0 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
		let nodeConst1 = normalize( ( nodeVar2 + nodeVar0 ) );
		let nodeConst2 = clamp( dot( nodeVar0, nodeConst1 ), 0.0, 1.0 );
		let nodeConst3 = exp2( ( ( ( nodeConst2 * -5.55473 ) - 6.98316 ) * nodeConst2 ) );
		dynDirectionalSpecular = ( dynDirectionalSpecular + ( ( nodeConst0 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst3 ) ) ) + vec3<f32>( ( 1.0 * nodeConst3 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst1 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );

	}

	directDiffuse = ( directDiffuse + dynDirectionalDiffuse );
	directSpecular = ( directSpecular + dynDirectionalSpecular );
	irradiance = ( irradiance + render.nodeUniform12 );
	dynPointDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynPointSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	var nodeVar3 : vec3<f32> = v_positionView;

	for ( var i : i32 = 0; i < render.nodeUniform13; i ++ ) {

		nodeVar4 = ( nodeUniform14.value[ i ].xyz - nodeVar3 );
		nodeVar5 = normalize( nodeVar4 );
		nodeVar6 = ( nodeUniform15.value[ i ].xyz * vec3<f32>( fn54( length( nodeVar4 ), nodeUniform14.value[ i ].w, nodeUniform16.value[ i ].x ) ) );
		let nodeConst4 = ( vec3<f32>( clamp( dot( normalView, nodeVar5 ), 0.0, 1.0 ) ) * nodeVar6 );
		dynPointDiffuse = ( dynPointDiffuse + ( nodeConst4 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
		let nodeConst5 = normalize( ( nodeVar5 + nodeVar0 ) );
		let nodeConst6 = clamp( dot( nodeVar0, nodeConst5 ), 0.0, 1.0 );
		let nodeConst7 = exp2( ( ( ( nodeConst6 * -5.55473 ) - 6.98316 ) * nodeConst6 ) );
		dynPointSpecular = ( dynPointSpecular + ( ( nodeConst4 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst7 ) ) ) + vec3<f32>( ( 1.0 * nodeConst7 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst5 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );

	}

	directDiffuse = ( directDiffuse + dynPointDiffuse );
	directSpecular = ( directSpecular + dynPointSpecular );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
