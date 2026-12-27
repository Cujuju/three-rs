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
@binding( 1 ) @group( 1 ) var nodeUniform15_sampler : sampler_comparison;
@binding( 2 ) @group( 1 ) var nodeUniform15 : texture_depth_2d;
@binding( 3 ) @group( 1 ) var nodeUniform19_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform19 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform29_sampler : sampler_comparison;
@binding( 6 ) @group( 1 ) var nodeUniform29 : texture_depth_2d;
@binding( 7 ) @group( 1 ) var nodeUniform33_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform33 : texture_2d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform43_sampler : sampler_comparison;
@binding( 10 ) @group( 1 ) var nodeUniform43 : texture_depth_2d;
@binding( 11 ) @group( 1 ) var nodeUniform47_sampler : sampler;
@binding( 12 ) @group( 1 ) var nodeUniform47 : texture_2d<f32>;
@binding( 13 ) @group( 1 ) var nodeUniform57_sampler : sampler_comparison;
@binding( 14 ) @group( 1 ) var nodeUniform57 : texture_depth_2d;
@binding( 15 ) @group( 1 ) var nodeUniform61_sampler : sampler;
@binding( 16 ) @group( 1 ) var nodeUniform61 : texture_2d<f32>;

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
	nodeUniform22 : f32,
	nodeUniform23 : f32,
	nodeUniform10 : vec3<f32>,
	nodeUniform36 : f32,
	nodeUniform37 : f32,
	nodeUniform25 : vec3<f32>,
	nodeUniform50 : f32,
	nodeUniform51 : f32,
	nodeUniform39 : vec3<f32>,
	nodeUniform64 : f32,
	nodeUniform65 : f32,
	nodeUniform53 : vec3<f32>,
	nodeUniform20 : vec3<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform11 : mat4x4<f32>,
	nodeUniform34 : vec3<f32>,
	nodeUniform35 : vec3<f32>,
	nodeUniform26 : mat4x4<f32>,
	nodeUniform48 : vec3<f32>,
	nodeUniform49 : vec3<f32>,
	nodeUniform40 : mat4x4<f32>,
	nodeUniform62 : vec3<f32>,
	nodeUniform63 : vec3<f32>,
	nodeUniform54 : mat4x4<f32>,
	nodeUniform8 : vec3<f32>,
	nodeUniform24 : vec3<f32>,
	nodeUniform38 : vec3<f32>,
	nodeUniform52 : vec3<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : vec2<f32>,
	nodeUniform18 : f32,
	nodeUniform27 : f32,
	nodeUniform28 : f32,
	nodeUniform30 : f32,
	nodeUniform31 : vec2<f32>,
	nodeUniform32 : f32,
	nodeUniform41 : f32,
	nodeUniform42 : f32,
	nodeUniform44 : f32,
	nodeUniform45 : vec2<f32>,
	nodeUniform46 : f32,
	nodeUniform55 : f32,
	nodeUniform56 : f32,
	nodeUniform58 : f32,
	nodeUniform59 : vec2<f32>,
	nodeUniform60 : f32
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
var<private> nodeVar0 : f32;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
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
	let nodeConst2 = ( render.nodeUniform11 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform13 ) ) ), 1.0 ) );
	let nodeConst3 = ( nodeConst2.xyz / vec3<f32>( nodeConst2.w ) );
	let nodeConst4 = vec3<f32>( nodeConst3.x, ( 1.0 - nodeConst3.y ), ( nodeConst3.z + render.nodeUniform14 ) );

	if ( ( ( ( ( ( nodeConst4.x >= 0.0 ) && ( nodeConst4.x <= 1.0 ) ) && ( nodeConst4.y >= 0.0 ) ) && ( nodeConst4.y <= 1.0 ) ) && ( nodeConst4.z <= 1.0 ) ) ) {

		let nodeConst5 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst6 = ( vec2<f32>( render.nodeUniform16 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform17 ) );
		let nodeConst7 = ( nodeConst4.xy + ( fn35( 0, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar1 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst7, nodeConst4.z );
		let nodeConst8 = ( nodeConst4.xy + ( fn35( 1, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar2 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst8, nodeConst4.z );
		let nodeConst9 = ( nodeConst4.xy + ( fn35( 2, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar3 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst9, nodeConst4.z );
		let nodeConst10 = ( nodeConst4.xy + ( fn35( 3, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar4 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst10, nodeConst4.z );
		let nodeConst11 = ( nodeConst4.xy + ( fn35( 4, 5, nodeConst5 ) * nodeConst6 ) );
		nodeVar5 = textureSampleCompare( nodeUniform15, nodeUniform15_sampler, nodeConst11, nodeConst4.z );
		nodeVar0 = ( ( ( ( ( nodeVar1 + nodeVar2 ) + nodeVar3 ) + nodeVar4 ) + nodeVar5 ) * 0.2 );

	} else {

		nodeVar0 = 1.0;

	}

	nodeVar6 = mix( 1.0, nodeVar0, render.nodeUniform18 );
	let nodeConst12 = ( vec2<f32>( 0.5 ) / vec2<f32>( textureDimensions( nodeUniform19, 0 ) ) );
	let nodeConst13 = ( render.nodeUniform11 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst14 = ( ( nodeConst13.xyz / vec3<f32>( nodeConst13.w ) ) - vec3<f32>( 0.5 ) );
	nodeVar7 = textureSampleLevel( nodeUniform19, nodeUniform19_sampler, vec2<f32>( ( ( ( ( acos( dot( nodeConst1, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform20 - render.nodeUniform21 ), 0.0 ) ).xyz ) ) ) - 0.0 ) / ( 3.141592653589793 - 0.0 ) ) * ( ( 1.0 - nodeConst12.x ) - nodeConst12.x ) ) + nodeConst12.x ), ( ( ( ( ( atan2( nodeConst14.y, nodeConst14.x ) - -3.141592653589793 ) / ( 3.141592653589793 - -3.141592653589793 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) + nodeConst12.y ) ), 0.0 ).x;
	let nodeConst15 = ( vec3<f32>( clamp( dot( normalView, nodeConst1 ), 0.0, 1.0 ) ) * ( ( ( render.nodeUniform10 * vec3<f32>( nodeVar6 ) ) * vec3<f32>( nodeVar7 ) ) * vec3<f32>( fn54( length( nodeConst0 ), render.nodeUniform22, render.nodeUniform23 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst15 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst16 = normalize( ( nodeConst1 + positionViewDirection ) );
	let nodeConst17 = clamp( dot( positionViewDirection, nodeConst16 ), 0.0, 1.0 );
	let nodeConst18 = exp2( ( ( ( nodeConst17 * -5.55473 ) - 6.98316 ) * nodeConst17 ) );
	directSpecular = ( directSpecular + ( ( nodeConst15 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst18 ) ) ) + vec3<f32>( ( 1.0 * nodeConst18 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst16 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	let nodeConst19 = ( render.nodeUniform24 - v_positionView );
	let nodeConst20 = normalize( nodeConst19 );
	shadowPositionWorld = v_positionWorld;
	let nodeConst21 = ( render.nodeUniform26 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform27 ) ) ), 1.0 ) );
	let nodeConst22 = ( nodeConst21.xyz / vec3<f32>( nodeConst21.w ) );
	let nodeConst23 = vec3<f32>( nodeConst22.x, ( 1.0 - nodeConst22.y ), ( nodeConst22.z + render.nodeUniform28 ) );

	if ( ( ( ( ( ( nodeConst23.x >= 0.0 ) && ( nodeConst23.x <= 1.0 ) ) && ( nodeConst23.y >= 0.0 ) ) && ( nodeConst23.y <= 1.0 ) ) && ( nodeConst23.z <= 1.0 ) ) ) {

		let nodeConst24 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst25 = ( vec2<f32>( render.nodeUniform30 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform31 ) );
		let nodeConst26 = ( nodeConst23.xy + ( fn35( 0, 5, nodeConst24 ) * nodeConst25 ) );
		nodeVar9 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, nodeConst26, nodeConst23.z );
		let nodeConst27 = ( nodeConst23.xy + ( fn35( 1, 5, nodeConst24 ) * nodeConst25 ) );
		nodeVar10 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, nodeConst27, nodeConst23.z );
		let nodeConst28 = ( nodeConst23.xy + ( fn35( 2, 5, nodeConst24 ) * nodeConst25 ) );
		nodeVar11 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, nodeConst28, nodeConst23.z );
		let nodeConst29 = ( nodeConst23.xy + ( fn35( 3, 5, nodeConst24 ) * nodeConst25 ) );
		nodeVar12 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, nodeConst29, nodeConst23.z );
		let nodeConst30 = ( nodeConst23.xy + ( fn35( 4, 5, nodeConst24 ) * nodeConst25 ) );
		nodeVar13 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, nodeConst30, nodeConst23.z );
		nodeVar8 = ( ( ( ( ( nodeVar9 + nodeVar10 ) + nodeVar11 ) + nodeVar12 ) + nodeVar13 ) * 0.2 );

	} else {

		nodeVar8 = 1.0;

	}

	nodeVar14 = mix( 1.0, nodeVar8, render.nodeUniform32 );
	let nodeConst31 = ( vec2<f32>( 0.5 ) / vec2<f32>( textureDimensions( nodeUniform33, 0 ) ) );
	let nodeConst32 = ( render.nodeUniform26 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst33 = ( ( nodeConst32.xyz / vec3<f32>( nodeConst32.w ) ) - vec3<f32>( 0.5 ) );
	nodeVar15 = textureSampleLevel( nodeUniform33, nodeUniform33_sampler, vec2<f32>( ( ( ( ( acos( dot( nodeConst20, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform34 - render.nodeUniform35 ), 0.0 ) ).xyz ) ) ) - 0.0 ) / ( 3.141592653589793 - 0.0 ) ) * ( ( 1.0 - nodeConst31.x ) - nodeConst31.x ) ) + nodeConst31.x ), ( ( ( ( ( atan2( nodeConst33.y, nodeConst33.x ) - -3.141592653589793 ) / ( 3.141592653589793 - -3.141592653589793 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) + nodeConst31.y ) ), 0.0 ).x;
	let nodeConst34 = ( vec3<f32>( clamp( dot( normalView, nodeConst20 ), 0.0, 1.0 ) ) * ( ( ( render.nodeUniform25 * vec3<f32>( nodeVar14 ) ) * vec3<f32>( nodeVar15 ) ) * vec3<f32>( fn54( length( nodeConst19 ), render.nodeUniform36, render.nodeUniform37 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst34 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	let nodeConst35 = normalize( ( nodeConst20 + positionViewDirection ) );
	let nodeConst36 = clamp( dot( positionViewDirection, nodeConst35 ), 0.0, 1.0 );
	let nodeConst37 = exp2( ( ( ( nodeConst36 * -5.55473 ) - 6.98316 ) * nodeConst36 ) );
	directSpecular = ( directSpecular + ( ( nodeConst34 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst37 ) ) ) + vec3<f32>( ( 1.0 * nodeConst37 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst35 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	let nodeConst38 = ( render.nodeUniform38 - v_positionView );
	let nodeConst39 = normalize( nodeConst38 );
	shadowPositionWorld = v_positionWorld;
	let nodeConst40 = ( render.nodeUniform40 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform41 ) ) ), 1.0 ) );
	let nodeConst41 = ( nodeConst40.xyz / vec3<f32>( nodeConst40.w ) );
	let nodeConst42 = vec3<f32>( nodeConst41.x, ( 1.0 - nodeConst41.y ), ( nodeConst41.z + render.nodeUniform42 ) );

	if ( ( ( ( ( ( nodeConst42.x >= 0.0 ) && ( nodeConst42.x <= 1.0 ) ) && ( nodeConst42.y >= 0.0 ) ) && ( nodeConst42.y <= 1.0 ) ) && ( nodeConst42.z <= 1.0 ) ) ) {

		let nodeConst43 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst44 = ( vec2<f32>( render.nodeUniform44 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform45 ) );
		let nodeConst45 = ( nodeConst42.xy + ( fn35( 0, 5, nodeConst43 ) * nodeConst44 ) );
		nodeVar17 = textureSampleCompare( nodeUniform43, nodeUniform43_sampler, nodeConst45, nodeConst42.z );
		let nodeConst46 = ( nodeConst42.xy + ( fn35( 1, 5, nodeConst43 ) * nodeConst44 ) );
		nodeVar18 = textureSampleCompare( nodeUniform43, nodeUniform43_sampler, nodeConst46, nodeConst42.z );
		let nodeConst47 = ( nodeConst42.xy + ( fn35( 2, 5, nodeConst43 ) * nodeConst44 ) );
		nodeVar19 = textureSampleCompare( nodeUniform43, nodeUniform43_sampler, nodeConst47, nodeConst42.z );
		let nodeConst48 = ( nodeConst42.xy + ( fn35( 3, 5, nodeConst43 ) * nodeConst44 ) );
		nodeVar20 = textureSampleCompare( nodeUniform43, nodeUniform43_sampler, nodeConst48, nodeConst42.z );
		let nodeConst49 = ( nodeConst42.xy + ( fn35( 4, 5, nodeConst43 ) * nodeConst44 ) );
		nodeVar21 = textureSampleCompare( nodeUniform43, nodeUniform43_sampler, nodeConst49, nodeConst42.z );
		nodeVar16 = ( ( ( ( ( nodeVar17 + nodeVar18 ) + nodeVar19 ) + nodeVar20 ) + nodeVar21 ) * 0.2 );

	} else {

		nodeVar16 = 1.0;

	}

	nodeVar22 = mix( 1.0, nodeVar16, render.nodeUniform46 );
	let nodeConst50 = ( vec2<f32>( 0.5 ) / vec2<f32>( textureDimensions( nodeUniform47, 0 ) ) );
	let nodeConst51 = ( render.nodeUniform40 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst52 = ( ( nodeConst51.xyz / vec3<f32>( nodeConst51.w ) ) - vec3<f32>( 0.5 ) );
	nodeVar23 = textureSampleLevel( nodeUniform47, nodeUniform47_sampler, vec2<f32>( ( ( ( ( acos( dot( nodeConst39, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform48 - render.nodeUniform49 ), 0.0 ) ).xyz ) ) ) - 0.0 ) / ( 3.141592653589793 - 0.0 ) ) * ( ( 1.0 - nodeConst50.x ) - nodeConst50.x ) ) + nodeConst50.x ), ( ( ( ( ( atan2( nodeConst52.y, nodeConst52.x ) - -3.141592653589793 ) / ( 3.141592653589793 - -3.141592653589793 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) + nodeConst50.y ) ), 0.0 ).x;
	let nodeConst53 = ( vec3<f32>( clamp( dot( normalView, nodeConst39 ), 0.0, 1.0 ) ) * ( ( ( render.nodeUniform39 * vec3<f32>( nodeVar22 ) ) * vec3<f32>( nodeVar23 ) ) * vec3<f32>( fn54( length( nodeConst38 ), render.nodeUniform50, render.nodeUniform51 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst53 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	let nodeConst54 = normalize( ( nodeConst39 + positionViewDirection ) );
	let nodeConst55 = clamp( dot( positionViewDirection, nodeConst54 ), 0.0, 1.0 );
	let nodeConst56 = exp2( ( ( ( nodeConst55 * -5.55473 ) - 6.98316 ) * nodeConst55 ) );
	directSpecular = ( directSpecular + ( ( nodeConst53 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst56 ) ) ) + vec3<f32>( ( 1.0 * nodeConst56 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst54 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	let nodeConst57 = ( render.nodeUniform52 - v_positionView );
	let nodeConst58 = normalize( nodeConst57 );
	shadowPositionWorld = v_positionWorld;
	let nodeConst59 = ( render.nodeUniform54 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform55 ) ) ), 1.0 ) );
	let nodeConst60 = ( nodeConst59.xyz / vec3<f32>( nodeConst59.w ) );
	let nodeConst61 = vec3<f32>( nodeConst60.x, ( 1.0 - nodeConst60.y ), ( nodeConst60.z + render.nodeUniform56 ) );

	if ( ( ( ( ( ( nodeConst61.x >= 0.0 ) && ( nodeConst61.x <= 1.0 ) ) && ( nodeConst61.y >= 0.0 ) ) && ( nodeConst61.y <= 1.0 ) ) && ( nodeConst61.z <= 1.0 ) ) ) {

		let nodeConst62 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst63 = ( vec2<f32>( render.nodeUniform58 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform59 ) );
		let nodeConst64 = ( nodeConst61.xy + ( fn35( 0, 5, nodeConst62 ) * nodeConst63 ) );
		nodeVar25 = textureSampleCompare( nodeUniform57, nodeUniform57_sampler, nodeConst64, nodeConst61.z );
		let nodeConst65 = ( nodeConst61.xy + ( fn35( 1, 5, nodeConst62 ) * nodeConst63 ) );
		nodeVar26 = textureSampleCompare( nodeUniform57, nodeUniform57_sampler, nodeConst65, nodeConst61.z );
		let nodeConst66 = ( nodeConst61.xy + ( fn35( 2, 5, nodeConst62 ) * nodeConst63 ) );
		nodeVar27 = textureSampleCompare( nodeUniform57, nodeUniform57_sampler, nodeConst66, nodeConst61.z );
		let nodeConst67 = ( nodeConst61.xy + ( fn35( 3, 5, nodeConst62 ) * nodeConst63 ) );
		nodeVar28 = textureSampleCompare( nodeUniform57, nodeUniform57_sampler, nodeConst67, nodeConst61.z );
		let nodeConst68 = ( nodeConst61.xy + ( fn35( 4, 5, nodeConst62 ) * nodeConst63 ) );
		nodeVar29 = textureSampleCompare( nodeUniform57, nodeUniform57_sampler, nodeConst68, nodeConst61.z );
		nodeVar24 = ( ( ( ( ( nodeVar25 + nodeVar26 ) + nodeVar27 ) + nodeVar28 ) + nodeVar29 ) * 0.2 );

	} else {

		nodeVar24 = 1.0;

	}

	nodeVar30 = mix( 1.0, nodeVar24, render.nodeUniform60 );
	let nodeConst69 = ( vec2<f32>( 0.5 ) / vec2<f32>( textureDimensions( nodeUniform61, 0 ) ) );
	let nodeConst70 = ( render.nodeUniform54 * vec4<f32>( v_positionWorld, 1.0 ) );
	let nodeConst71 = ( ( nodeConst70.xyz / vec3<f32>( nodeConst70.w ) ) - vec3<f32>( 0.5 ) );
	nodeVar31 = textureSampleLevel( nodeUniform61, nodeUniform61_sampler, vec2<f32>( ( ( ( ( acos( dot( nodeConst58, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform62 - render.nodeUniform63 ), 0.0 ) ).xyz ) ) ) - 0.0 ) / ( 3.141592653589793 - 0.0 ) ) * ( ( 1.0 - nodeConst69.x ) - nodeConst69.x ) ) + nodeConst69.x ), ( ( ( ( ( atan2( nodeConst71.y, nodeConst71.x ) - -3.141592653589793 ) / ( 3.141592653589793 - -3.141592653589793 ) ) * ( 1.0 - 0.0 ) ) + 0.0 ) + nodeConst69.y ) ), 0.0 ).x;
	let nodeConst72 = ( vec3<f32>( clamp( dot( normalView, nodeConst58 ), 0.0, 1.0 ) ) * ( ( ( render.nodeUniform53 * vec3<f32>( nodeVar30 ) ) * vec3<f32>( nodeVar31 ) ) * vec3<f32>( fn54( length( nodeConst57 ), render.nodeUniform64, render.nodeUniform65 ) ) ) );
	directDiffuse = ( directDiffuse + ( nodeConst72 * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	let nodeConst73 = normalize( ( nodeConst58 + positionViewDirection ) );
	let nodeConst74 = clamp( dot( positionViewDirection, nodeConst73 ), 0.0, 1.0 );
	let nodeConst75 = exp2( ( ( ( nodeConst74 * -5.55473 ) - 6.98316 ) * nodeConst74 ) );
	directSpecular = ( directSpecular + ( ( nodeConst72 * ( ( ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst75 ) ) ) + vec3<f32>( ( 1.0 * nodeConst75 ) ) ) * vec3<f32>( 0.25 ) ) * vec3<f32>( ( ( ( ( Shininess * 0.5 ) + 1.0 ) * 0.3183098861837907 ) * pow( clamp( dot( normalView, nodeConst73 ), 0.0, 1.0 ), Shininess ) ) ) ) ) * vec3<f32>( 1.0 ) ) );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( ( irradiance * vec3<f32>( ambientOcclusion ) ), 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
