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
@binding( 3 ) @group( 1 ) var nodeUniform17_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform17 : texture_cube<f32>;

struct renderStruct {
	nodeUniform0 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform13 : vec3<f32>,
	cameraWorldMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform12 : mat4x4<f32>,
	nodeUniform18 : mat4x4<f32>,
	nodeUniform20 : f32,
	nodeUniform21 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Metalness : f32;
var<private> Roughness : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> IOR : f32;
var<private> SpecularColor : vec3<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar0 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn126 ( specularColor : vec3<f32>, specularF90 : f32, dfg : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( ( specularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( specularF90 * dfg.y ) ) );
	let nodeConst1 = ( specularColor + ( ( vec3<f32>( 1.0 ) - specularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst2 = ( 1.0 - ( dfg.x + dfg.y ) );

	return ( nodeConst0 + ( ( ( nodeConst0 * nodeConst1 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst2 ) * nodeConst1 ) ) ) * vec3<f32>( nodeConst2 ) ) );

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


fn fn120 ( alpha : f32, dotNL : f32, dotNV : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );

	return ( 0.5 / max( ( ( dotNL * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNV * dotNV ) ) ) ) ) + ( dotNV * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNL * dotNL ) ) ) ) ) ), 0.000001 ) );

}


fn fn122 ( alpha : f32, dotNH : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );
	let nodeConst1 = ( 1.0 - ( ( dotNH * dotNH ) * ( 1.0 - nodeConst0 ) ) );

	return ( ( nodeConst0 / ( nodeConst1 * nodeConst1 ) ) * 0.3183098861837907 );

}




@fragment
fn main( @location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) nodeVarying5 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec2<f32>( ( vec2<f32>( 0.0, 360.0 )[ 0u ] * 0.017453292519943295 ), ( vec2<f32>( 0.0, 360.0 )[ 1u ] * 0.017453292519943295 ) );
	let nodeConst1 = ( ( ( nodeVarying5 * vec2<f32>( 3.0 ) ) + vec2<f32>( ( render.nodeUniform0 * 0.08 ), ( render.nodeUniform0 * 0.04 ) ) ) * vec2<f32>( 2.2, 2.2 ) );
	let nodeConst2 = ( nodeConst1 * vec2<f32>( 3.4641016151377544 ) );
	let nodeConst3 = vec2<f32>( ( nodeConst2[ 0u ] + ( -0.57735027 * nodeConst2[ 1u ] ) ), ( 1.15470054 * nodeConst2[ 1u ] ) );
	let nodeConst4 = floor( nodeConst3 );
	let nodeConst5 = fract( nodeConst3 );
	let nodeConst6 = ( ( 1.0 - nodeConst5[ 0u ] ) - nodeConst5[ 1u ] );
	let nodeConst7 = step( 0.0, ( 0.0 - nodeConst6 ) );
	let nodeConst8 = ( nodeConst4 + vec2<f32>( nodeConst7, nodeConst7 ) );
	let nodeConst9 = ( nodeConst8 + vec2<f32>( 0.12345, 0.12345 ) );
	let nodeConst10 = fract( ( vec3<f32>( nodeConst9[ 0u ], nodeConst9[ 1u ], nodeConst9[ 0u ] ) * vec3<f32>( 0.1031, 0.103, 0.0973 ) ) );
	let nodeConst11 = ( nodeConst10 + vec3<f32>( dot( nodeConst10, ( vec3<f32>( nodeConst10[ 1u ], nodeConst10[ 2u ], nodeConst10[ 0u ] ) + vec3<f32>( 33.33 ) ) ) ) );
	let nodeConst12 = fract( ( ( vec2<f32>( nodeConst11[ 0u ], nodeConst11[ 0u ] ) + vec2<f32>( nodeConst11[ 1u ], nodeConst11[ 2u ] ) ) * vec2<f32>( nodeConst11[ 2u ], nodeConst11[ 1u ] ) ) );
	let nodeConst13 = ( 1.0 - nodeConst7 );
	let nodeConst14 = ( nodeConst4 + vec2<f32>( nodeConst7, nodeConst13 ) );
	let nodeConst15 = ( nodeConst14 + vec2<f32>( 0.12345, 0.12345 ) );
	let nodeConst16 = fract( ( vec3<f32>( nodeConst15[ 0u ], nodeConst15[ 1u ], nodeConst15[ 0u ] ) * vec3<f32>( 0.1031, 0.103, 0.0973 ) ) );
	let nodeConst17 = ( nodeConst16 + vec3<f32>( dot( nodeConst16, ( vec3<f32>( nodeConst16[ 1u ], nodeConst16[ 2u ], nodeConst16[ 0u ] ) + vec3<f32>( 33.33 ) ) ) ) );
	let nodeConst18 = fract( ( ( vec2<f32>( nodeConst17[ 0u ], nodeConst17[ 0u ] ) + vec2<f32>( nodeConst17[ 1u ], nodeConst17[ 2u ] ) ) * vec2<f32>( nodeConst17[ 2u ], nodeConst17[ 1u ] ) ) );
	let nodeConst19 = ( nodeConst4 + vec2<f32>( nodeConst13, nodeConst7 ) );
	let nodeConst20 = ( nodeConst19 + vec2<f32>( 0.12345, 0.12345 ) );
	let nodeConst21 = fract( ( vec3<f32>( nodeConst20[ 0u ], nodeConst20[ 1u ], nodeConst20[ 0u ] ) * vec3<f32>( 0.1031, 0.103, 0.0973 ) ) );
	let nodeConst22 = ( nodeConst21 + vec3<f32>( dot( nodeConst21, ( vec3<f32>( nodeConst21[ 1u ], nodeConst21[ 2u ], nodeConst21[ 0u ] ) + vec3<f32>( 33.33 ) ) ) ) );
	let nodeConst23 = fract( ( ( vec2<f32>( nodeConst22[ 0u ], nodeConst22[ 0u ] ) + vec2<f32>( nodeConst22[ 1u ], nodeConst22[ 2u ] ) ) * vec2<f32>( nodeConst22[ 2u ], nodeConst22[ 1u ] ) ) );
	let nodeConst24 = mix( vec3<f32>( nodeConst0[ 0u ], nodeConst0[ 0u ], nodeConst0[ 0u ] ), vec3<f32>( nodeConst0[ 1u ], nodeConst0[ 1u ], nodeConst0[ 1u ] ), ( vec3<f32>( nodeConst12[ 0u ], nodeConst18[ 0u ], nodeConst23[ 0u ] ) * vec3<f32>( 0.25 ) ) );
	let nodeConst25 = cos( nodeConst24[ 0u ] );
	let nodeConst26 = ( nodeConst8 / vec2<f32>( 3.4641016151377544 ) );
	let nodeConst27 = vec2<f32>( ( nodeConst26[ 0u ] + ( 0.5 * nodeConst26[ 1u ] ) ), ( 0.8660254 * nodeConst26[ 1u ] ) );
	let nodeConst28 = ( nodeConst1 - nodeConst27 );
	let nodeConst29 = sin( nodeConst24[ 0u ] );
	let nodeConst30 = mix( vec3<f32>( 1.0, 1.0, 1.0 ), mix( vec3<f32>( vec2<f32>( 0.5, 2.0 )[ 0u ], vec2<f32>( 0.5, 2.0 )[ 0u ], vec2<f32>( 0.5, 2.0 )[ 0u ] ), vec3<f32>( vec2<f32>( 0.5, 2.0 )[ 1u ], vec2<f32>( 0.5, 2.0 )[ 1u ], vec2<f32>( 0.5, 2.0 )[ 1u ] ), vec3<f32>( nodeConst12[ 1u ], nodeConst18[ 1u ], nodeConst23[ 1u ] ) ), 0.1 );
	let nodeConst31 = max( nodeConst30[ 0u ], 0.000001 );
	let nodeConst32 = dot( floor( ( ( ( ( ( vec2<f32>( ( ( nodeConst25 * nodeConst28[ 0u ] ) - ( nodeConst29 * nodeConst28[ 1u ] ) ), ( ( nodeConst29 * nodeConst28[ 0u ] ) + ( nodeConst25 * nodeConst28[ 1u ] ) ) ) / vec2<f32>( nodeConst31, nodeConst31 ) ) + nodeConst27 ) + mix( vec2<f32>( vec2<f32>( 0.0, 1.0 )[ 0u ], vec2<f32>( 0.0, 1.0 )[ 0u ] ), vec2<f32>( vec2<f32>( 0.0, 1.0 )[ 1u ], vec2<f32>( 0.0, 1.0 )[ 1u ] ), ( nodeConst12 * vec2<f32>( 0.2 ) ) ) ) * vec2<f32>( 8.0, 8.0 ) ) - vec2<f32>( 0.0, 0.0 ) ) ), vec2<f32>( 1.0, 1.0 ) );
	let nodeConst33 = mix( vec3<f32>( 0.0, 0.0, 0.0 ), vec3<f32>( 1.0, 1.0, 1.0 ), ( nodeConst32 - ( 2.0 * floor( ( nodeConst32 / 2.0 ) ) ) ) );
	let nodeConst34 = cos( nodeConst24[ 1u ] );
	let nodeConst35 = ( nodeConst14 / vec2<f32>( 3.4641016151377544 ) );
	let nodeConst36 = vec2<f32>( ( nodeConst35[ 0u ] + ( 0.5 * nodeConst35[ 1u ] ) ), ( 0.8660254 * nodeConst35[ 1u ] ) );
	let nodeConst37 = ( nodeConst1 - nodeConst36 );
	let nodeConst38 = sin( nodeConst24[ 1u ] );
	let nodeConst39 = max( nodeConst30[ 1u ], 0.000001 );
	let nodeConst40 = dot( floor( ( ( ( ( ( vec2<f32>( ( ( nodeConst34 * nodeConst37[ 0u ] ) - ( nodeConst38 * nodeConst37[ 1u ] ) ), ( ( nodeConst38 * nodeConst37[ 0u ] ) + ( nodeConst34 * nodeConst37[ 1u ] ) ) ) / vec2<f32>( nodeConst39, nodeConst39 ) ) + nodeConst36 ) + mix( vec2<f32>( vec2<f32>( 0.0, 1.0 )[ 0u ], vec2<f32>( 0.0, 1.0 )[ 0u ] ), vec2<f32>( vec2<f32>( 0.0, 1.0 )[ 1u ], vec2<f32>( 0.0, 1.0 )[ 1u ] ), ( nodeConst18 * vec2<f32>( 0.2 ) ) ) ) * vec2<f32>( 8.0, 8.0 ) ) - vec2<f32>( 0.0, 0.0 ) ) ), vec2<f32>( 1.0, 1.0 ) );
	let nodeConst41 = mix( vec3<f32>( 0.0, 0.0, 0.0 ), vec3<f32>( 1.0, 1.0, 1.0 ), ( nodeConst40 - ( 2.0 * floor( ( nodeConst40 / 2.0 ) ) ) ) );
	let nodeConst42 = cos( nodeConst24[ 2u ] );
	let nodeConst43 = ( nodeConst19 / vec2<f32>( 3.4641016151377544 ) );
	let nodeConst44 = vec2<f32>( ( nodeConst43[ 0u ] + ( 0.5 * nodeConst43[ 1u ] ) ), ( 0.8660254 * nodeConst43[ 1u ] ) );
	let nodeConst45 = ( nodeConst1 - nodeConst44 );
	let nodeConst46 = sin( nodeConst24[ 2u ] );
	let nodeConst47 = max( nodeConst30[ 2u ], 0.000001 );
	let nodeConst48 = dot( floor( ( ( ( ( ( vec2<f32>( ( ( nodeConst42 * nodeConst45[ 0u ] ) - ( nodeConst46 * nodeConst45[ 1u ] ) ), ( ( nodeConst46 * nodeConst45[ 0u ] ) + ( nodeConst42 * nodeConst45[ 1u ] ) ) ) / vec2<f32>( nodeConst47, nodeConst47 ) ) + nodeConst44 ) + mix( vec2<f32>( vec2<f32>( 0.0, 1.0 )[ 0u ], vec2<f32>( 0.0, 1.0 )[ 0u ] ), vec2<f32>( vec2<f32>( 0.0, 1.0 )[ 1u ], vec2<f32>( 0.0, 1.0 )[ 1u ] ), ( nodeConst23 * vec2<f32>( 0.2 ) ) ) ) * vec2<f32>( 8.0, 8.0 ) ) - vec2<f32>( 0.0, 0.0 ) ) ), vec2<f32>( 1.0, 1.0 ) );
	let nodeConst49 = mix( vec3<f32>( 0.0, 0.0, 0.0 ), vec3<f32>( 1.0, 1.0, 1.0 ), ( nodeConst48 - ( 2.0 * floor( ( nodeConst48 / 2.0 ) ) ) ) );
	let nodeConst50 = ( ( 2.0 * nodeConst7 ) - 1.0 );
	let nodeConst51 = ( mix( vec3<f32>( 1.0, 1.0, 1.0 ), vec3<f32>( dot( nodeConst33, vec3<f32>( 0.2722287, 0.6740818, 0.0536895 ) ), dot( nodeConst41, vec3<f32>( 0.2722287, 0.6740818, 0.0536895 ) ), dot( nodeConst49, vec3<f32>( 0.2722287, 0.6740818, 0.0536895 ) ) ), vec3<f32>( 0.25, 0.25, 0.25 ) ) * pow( vec3<f32>( ( ( 0.0 - nodeConst6 ) * nodeConst50 ), ( nodeConst7 - ( nodeConst5[ 1u ] * nodeConst50 ) ), ( nodeConst7 - ( nodeConst5[ 0u ] * nodeConst50 ) ) ), vec3<f32>( 7.0, 7.0, 7.0 ) ) );
	let nodeConst52 = ( nodeConst51 / vec3<f32>( ( ( nodeConst51[ 0u ] + nodeConst51[ 1u ] ) + nodeConst51[ 2u ] ) ) );
	let nodeConst53 = ( ( ( 1.0 / clamp( 0.35, 0.001, 0.999 ) ) - 2.0 ) * ( 1.0 - ( 2.0 * nodeConst52[ 0u ] ) ) );
	let nodeConst54 = ( ( ( 1.0 / clamp( 0.35, 0.001, 0.999 ) ) - 2.0 ) * ( 1.0 - ( 2.0 * nodeConst52[ 1u ] ) ) );
	let nodeConst55 = ( ( ( 1.0 / clamp( 0.35, 0.001, 0.999 ) ) - 2.0 ) * ( 1.0 - ( 2.0 * nodeConst52[ 2u ] ) ) );
	let nodeConst56 = vec3<f32>( mix( ( nodeConst52[ 0u ] / ( nodeConst53 + 1.0 ) ), ( ( nodeConst53 - nodeConst52[ 0u ] ) / ( nodeConst53 - 1.0 ) ), step( 0.5, nodeConst52[ 0u ] ) ), mix( ( nodeConst52[ 1u ] / ( nodeConst54 + 1.0 ) ), ( ( nodeConst54 - nodeConst52[ 1u ] ) / ( nodeConst54 - 1.0 ) ), step( 0.5, nodeConst52[ 1u ] ) ), mix( ( nodeConst52[ 2u ] / ( nodeConst55 + 1.0 ) ), ( ( nodeConst55 - nodeConst52[ 2u ] ) / ( nodeConst55 - 1.0 ) ), step( 0.5, nodeConst52[ 2u ] ) ) );
	let nodeConst57 = mix( nodeConst52, ( nodeConst56 / vec3<f32>( ( ( nodeConst56[ 0u ] + nodeConst56[ 1u ] ) + nodeConst56[ 2u ] ) ) ), step( 0.000001, abs( ( 0.35 - 0.5 ) ) ) );
	DiffuseColor = vec4<f32>( ( ( ( vec3<f32>( nodeConst57[ 0u ] ) * nodeConst33 ) + ( vec3<f32>( nodeConst57[ 1u ] ) * nodeConst41 ) ) + ( vec3<f32>( nodeConst57[ 2u ] ) * nodeConst49 ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	Metalness = object.nodeUniform2;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst58 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( object.nodeUniform3, 0.045 ) + max( max( nodeConst58.x, nodeConst58.y ), nodeConst58.z ) ), 1.0 );
	IOR = object.nodeUniform6;
	let nodeConst59 = ( ( IOR - 1.0 ) / ( IOR + 1.0 ) );
	SpecularColor = ( min( ( vec3<f32>( ( nodeConst59 * nodeConst59 ) ) * object.nodeUniform7 ), vec3<f32>( 1.0, 1.0, 1.0 ) ) * vec3<f32>( object.nodeUniform8 ) );
	SpecularColorBlended = mix( SpecularColor, DiffuseColor.xyz, Metalness );
	SpecularF90 = mix( object.nodeUniform8, 1.0, Metalness );
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform2 ) ) );
	EmissiveColor = ( object.nodeUniform9 * vec3<f32>( object.nodeUniform10 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst60 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar0 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, nodeConst60, 0.0 ).xy;
	let dfg = nodeVar0;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	let nodeConst61 = ( render.nodeUniform13 - v_positionView );
	let nodeConst62 = normalize( nodeConst61 );
	nodeVar1 = ( vec3<f32>( clamp( dot( normalView, nodeConst62 ), 0.0, 1.0 ) ) * ( render.nodeUniform14 * vec3<f32>( fn54( length( nodeConst61 ), render.nodeUniform15, render.nodeUniform16 ) ) ) );
	let nodeConst63 = clamp( dot( positionViewDirection, normalize( ( nodeConst62 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst64 = exp2( ( ( ( nodeConst63 * -5.55473 ) - 6.98316 ) * nodeConst63 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar1 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst64 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst64 ) ) ) ) ) );
	let nodeConst65 = normalize( ( nodeConst62 + positionViewDirection ) );
	let nodeConst66 = clamp( dot( positionViewDirection, nodeConst65 ), 0.0, 1.0 );
	let nodeConst67 = exp2( ( ( ( nodeConst66 * -5.55473 ) - 6.98316 ) * nodeConst66 ) );
	let nodeConst68 = max( Roughness, 0.045 );
	let nodeConst69 = ( nodeConst68 * nodeConst68 );
	directSpecular = ( directSpecular + ( ( nodeVar1 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst67 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst67 ) ) ) * vec3<f32>( fn120( nodeConst69, clamp( dot( normalView, nodeConst62 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst69, clamp( dot( normalView, nodeConst65 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	let nodeConst70 = normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), normalView ), normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) ), 0.0 ) ).xyz );
	let nodeConst71 = ( object.nodeUniform18 * vec4<f32>( nodeConst70, 1.0 ) );
	let nodeConst72 = clamp( Roughness, 0.0, 1.0 );
	nodeVar2 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, vec3<f32>( ( - nodeConst71.x ), nodeConst71.yz ), ( ( object.nodeUniform20 * nodeConst72 ) * ( 2.0 - nodeConst72 ) ) );
	radiance = ( radiance + ( nodeVar2.xyz * vec3<f32>( object.nodeUniform21 ) ) );
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst73 = ( object.nodeUniform18 * vec4<f32>( normalWorld, 1.0 ) );
	let nodeConst74 = clamp( 1.0, 0.0, 1.0 );
	nodeVar3 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, vec3<f32>( ( - nodeConst73.x ), nodeConst73.yz ), ( ( object.nodeUniform20 * nodeConst74 ) * ( 2.0 - nodeConst74 ) ) );
	irradiance = ( irradiance + ( ( nodeVar3.xyz * vec3<f32>( 3.141592653589793 ) ) * vec3<f32>( object.nodeUniform21 ) ) );
	nodeVar4 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = ( indirectDiffuse + nodeVar4 );
	nodeVar5 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = ( indirectSpecular + nodeVar5 );
	let nodeConst75 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst75 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst75 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst75 ) ), vec3<f32>( nodeConst75 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
