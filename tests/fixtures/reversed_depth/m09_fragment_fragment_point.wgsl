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
@binding( 1 ) @group( 1 ) var nodeUniform21_sampler : sampler_comparison;
@binding( 2 ) @group( 1 ) var nodeUniform21 : texture_depth_cube;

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
	nodeUniform10 : vec3<f32>,
	nodeUniform23 : f32,
	nodeUniform24 : f32,
	nodeUniform8 : vec3<f32>,
	nodeUniform11 : mat4x4<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : vec2<f32>,
	nodeUniform18 : f32,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform22 : f32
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
var<private> shadowPositionWorld : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> positionViewDirection : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn fn35 ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

}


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
	@location( 3 ) v_positionViewDirection : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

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
	shadowPositionWorld = v_positionWorld;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst2 = ( render.nodeUniform11 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform13 ) ) ), 1.0 ) ).xyz;
	let nodeConst3 = abs( nodeConst2 );
	nodeVar0 = 1.0;
	let nodeConst4 = max( max( nodeConst3.x, nodeConst3.y ), nodeConst3.z );

	if ( ( ( ( nodeConst4 - render.nodeUniform14 ) <= 0.0 ) && ( ( nodeConst4 - render.nodeUniform15 ) >= 0.0 ) ) ) {

		let nodeConst5 = ( render.nodeUniform16 / render.nodeUniform17.x );
		let nodeConst6 = normalize( nodeConst2 );
		let nodeConst7 = abs( nodeConst6 );

		if ( ( nodeConst7.x > nodeConst7.z ) ) {

			nodeVar1 = vec3<f32>( 0.0, 1.0, 0.0 );

		} else {

			nodeVar1 = vec3<f32>( 1.0, 0.0, 0.0 );

		}

		let nodeConst8 = normalize( cross( nodeConst6, nodeVar1 ) );
		let nodeConst9 = cross( nodeConst6, nodeConst8 );
		let nodeConst10 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst11 = ( render.nodeUniform19 - render.nodeUniform18 );
		let nodeConst12 = ( - ( ( render.nodeUniform18 / nodeConst11 ) + render.nodeUniform20 ) );
		let nodeConst13 = ( ( render.nodeUniform18 * render.nodeUniform19 ) / ( nodeConst11 * length( nodeConst2 ) ) );
		nodeVar2 = 0.0;

		for ( var i : i32 = 0; i < 5; i ++ ) {

			let nodeConst14 = fn35( i, 5, nodeConst10 );
			let nodeConst15 = ( nodeConst6 + ( ( ( nodeConst8 * vec3<f32>( nodeConst14.x ) ) + ( nodeConst9 * vec3<f32>( nodeConst14.y ) ) ) * vec3<f32>( nodeConst5 ) ) );
			let nodeConst16 = abs( nodeConst15 );
			let nodeConst17 = max( max( nodeConst16.x, nodeConst16.y ), nodeConst16.z );
			nodeVar3 = textureSampleCompare( nodeUniform21, nodeUniform21_sampler, vec3<f32>( ( - nodeConst15.x ), nodeConst15.yz ), ( nodeConst12 + ( nodeConst13 / nodeConst17 ) ) );
			nodeVar2 = ( nodeVar2 + nodeVar3 );

		}

		nodeVar0 = ( nodeVar2 * 0.2 );
		

	}

	nodeVar4 = mix( 1.0, nodeVar0, render.nodeUniform22 );
	let nodeConst18 = ( vec3<f32>( clamp( dot( normalView, nodeConst1 ), 0.0, 1.0 ) ) * ( ( render.nodeUniform10 * vec3<f32>( nodeVar4 ) ) * vec3<f32>( fn54( length( nodeConst0 ), render.nodeUniform23, render.nodeUniform24 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst18 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst19 = normalize( ( nodeConst1 + positionViewDirection ) );
	let nodeConst20 = clamp( dot( positionViewDirection, nodeConst19 ), 0.0, 1.0 );
	let nodeConst21 = exp2( ( ( ( nodeConst20 * -5.55473 ) - 6.98316 ) * nodeConst20 ) );
	directSpecular = ( directSpecular + ( ( nodeConst18 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst21 ) ) ) + vec3<f32>( ( 1.0 * nodeConst21 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst19 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
