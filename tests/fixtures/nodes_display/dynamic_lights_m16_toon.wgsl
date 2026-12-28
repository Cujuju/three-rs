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

struct nodeUniform7Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 1 ) @group( 0 )
var<uniform> nodeUniform7 : nodeUniform7Struct;

struct nodeUniform8Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 2 ) @group( 0 )
var<uniform> nodeUniform8 : nodeUniform8Struct;

struct nodeUniform12Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 3 ) @group( 0 )
var<uniform> nodeUniform12 : nodeUniform12Struct;

struct nodeUniform13Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 4 ) @group( 0 )
var<uniform> nodeUniform13 : nodeUniform13Struct;

struct nodeUniform14Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 5 ) @group( 0 )
var<uniform> nodeUniform14 : nodeUniform14Struct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform10 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform6 : i32,
	nodeUniform9 : vec3<f32>,
	nodeUniform11 : i32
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
var<private> dynDirectionalDiffuse : vec3<f32>;
var<private> dynDirectionalSpecular : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> dynPointDiffuse : vec3<f32>;
var<private> dynPointSpecular : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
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
	dynDirectionalDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynDirectionalSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;

	for ( var i : i32 = 0; i < render.nodeUniform6; i ++ ) {

		nodeVar0 = nodeUniform7.value[ i ].xyz;
		nodeVar1 = normalize( nodeUniform8.value[ i ].xyz );
		let nodeConst0 = vec2<f32>( ( ( dot( normalView, nodeVar1 ) * 0.5 ) + 0.5 ), 0.0 );
		dynDirectionalDiffuse = ( dynDirectionalDiffuse + ( ( mix( vec3<f32>( 0.7, 0.7, 0.7 ), vec3<f32>( 1.0, 1.0, 1.0 ), smoothstep( ( 0.7 - ( fwidth( nodeConst0 ) * vec2<f32>( 0.5 ) ).x ), ( 0.7 + ( fwidth( nodeConst0 ) * vec2<f32>( 0.5 ) ).x ), nodeConst0.x ) ) * nodeVar0 ) * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );

	}

	directDiffuse = ( directDiffuse + dynDirectionalDiffuse );
	directSpecular = ( directSpecular + dynDirectionalSpecular );
	irradiance = ( irradiance + render.nodeUniform9 );
	dynPointDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	dynPointSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	var nodeVar2 : vec3<f32> = v_positionView;

	for ( var i : i32 = 0; i < render.nodeUniform11; i ++ ) {

		nodeVar3 = ( nodeUniform12.value[ i ].xyz - nodeVar2 );
		nodeVar4 = normalize( nodeVar3 );
		nodeVar5 = ( nodeUniform13.value[ i ].xyz * vec3<f32>( fn54( length( nodeVar3 ), nodeUniform12.value[ i ].w, nodeUniform14.value[ i ].x ) ) );
		let nodeConst1 = vec2<f32>( ( ( dot( normalView, nodeVar4 ) * 0.5 ) + 0.5 ), 0.0 );
		dynPointDiffuse = ( dynPointDiffuse + ( ( mix( vec3<f32>( 0.7, 0.7, 0.7 ), vec3<f32>( 1.0, 1.0, 1.0 ), smoothstep( ( 0.7 - ( fwidth( nodeConst1 ) * vec2<f32>( 0.5 ) ).x ), ( 0.7 + ( fwidth( nodeConst1 ) * vec2<f32>( 0.5 ) ).x ), nodeConst1.x ) ) * nodeVar5 ) * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );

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
