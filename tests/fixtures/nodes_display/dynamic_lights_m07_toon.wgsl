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

struct nodeUniform13Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 1 ) @group( 0 )
var<uniform> nodeUniform13 : nodeUniform13Struct;

struct nodeUniform14Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 2 ) @group( 0 )
var<uniform> nodeUniform14 : nodeUniform14Struct;

struct nodeUniform15Struct {
	value : array< vec4<f32>, 4 >
};
@binding( 3 ) @group( 0 )
var<uniform> nodeUniform15 : nodeUniform15Struct;

struct nodeUniform17Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 4 ) @group( 0 )
var<uniform> nodeUniform17 : nodeUniform17Struct;

struct nodeUniform18Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 5 ) @group( 0 )
var<uniform> nodeUniform18 : nodeUniform18Struct;

struct nodeUniform19Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 6 ) @group( 0 )
var<uniform> nodeUniform19 : nodeUniform19Struct;

struct nodeUniform20Struct {
	value : array< vec4<f32>, 16 >
};
@binding( 7 ) @group( 0 )
var<uniform> nodeUniform20 : nodeUniform20Struct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform7 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform12 : i32,
	nodeUniform16 : i32,
	nodeUniform8 : vec3<f32>,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform6 : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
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
var<private> normalWorld : vec3<f32>;
var<private> dynSpotDiffuse : vec3<f32>;
var<private> dynSpotSpecular : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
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
	@location( 1 ) v_positionView : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	EmissiveColor = ( object.nodeUniform2 * vec3<f32>( object.nodeUniform3 ) );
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
	let nodeConst0 = ( render.nodeUniform6 - nodeVar0 );
	let nodeConst1 = vec2<f32>( ( ( dot( normalView, normalize( nodeConst0 ) ) * 0.5 ) + 0.5 ), 0.0 );
	directDiffuse = ( directDiffuse + ( ( mix( vec3<f32>( 0.7, 0.7, 0.7 ), vec3<f32>( 1.0, 1.0, 1.0 ), smoothstep( ( 0.7 - ( fwidth( nodeConst1 ) * vec2<f32>( 0.5 ) ).x ), ( 0.7 + ( fwidth( nodeConst1 ) * vec2<f32>( 0.5 ) ).x ), nodeConst1.x ) ) * ( render.nodeUniform8 * vec3<f32>( fn54( length( nodeConst0 ), render.nodeUniform9, render.nodeUniform10 ) ) ) ) * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );

	for ( var i : i32 = 0; i < render.nodeUniform12; i ++ ) {

		irradiance = ( irradiance + mix( nodeUniform13.value[ i ].xyz, nodeUniform14.value[ i ].xyz, ( ( dot( normalWorld, nodeUniform15.value[ i ].xyz ) * 0.5 ) + 0.5 ) ) );

	}

	dynSpotDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynSpotSpecular = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < render.nodeUniform16; i ++ ) {

		nodeVar1 = ( nodeUniform17.value[ i ].xyz - nodeVar0 );
		nodeVar2 = normalize( nodeVar1 );
		nodeVar3 = ( ( nodeUniform18.value[ i ].xyz * vec3<f32>( smoothstep( nodeUniform19.value[ i ].x, nodeUniform19.value[ i ].y, dot( nodeVar2, nodeUniform20.value[ i ].xyz ) ) ) ) * vec3<f32>( fn54( length( nodeVar1 ), nodeUniform17.value[ i ].w, nodeUniform20.value[ i ].w ) ) );
		let nodeConst2 = vec2<f32>( ( ( dot( normalView, nodeVar2 ) * 0.5 ) + 0.5 ), 0.0 );
		dynSpotDiffuse = ( dynSpotDiffuse + ( ( mix( vec3<f32>( 0.7, 0.7, 0.7 ), vec3<f32>( 1.0, 1.0, 1.0 ), smoothstep( ( 0.7 - ( fwidth( nodeConst2 ) * vec2<f32>( 0.5 ) ).x ), ( 0.7 + ( fwidth( nodeConst2 ) * vec2<f32>( 0.5 ) ).x ), nodeConst2.x ) ) * nodeVar3 ) * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );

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
