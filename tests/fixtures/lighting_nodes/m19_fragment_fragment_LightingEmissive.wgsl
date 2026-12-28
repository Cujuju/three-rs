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
@binding( 1 ) @group( 1 ) var nodeUniform13_sampler : sampler_comparison;
@binding( 2 ) @group( 1 ) var nodeUniform13 : texture_depth_cube;
@binding( 3 ) @group( 1 ) var nodeUniform25_sampler : sampler_comparison;
@binding( 4 ) @group( 1 ) var nodeUniform25 : texture_depth_2d;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform3 : mat3x3<f32>,
	nodeUniform5 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform20 : vec3<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform4 : vec3<f32>,
	nodeUniform7 : mat4x4<f32>,
	nodeUniform11 : f32,
	nodeUniform10 : f32,
	nodeUniform9 : f32,
	nodeUniform12 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : vec2<f32>,
	nodeUniform16 : f32,
	nodeUniform22 : mat4x4<f32>,
	nodeUniform23 : f32,
	nodeUniform24 : f32,
	nodeUniform26 : f32,
	nodeUniform27 : vec2<f32>,
	nodeUniform28 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar0 : f32;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> indirectDiffuse : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> directDiffuse_1 : vec3<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> indirectDiffuse_1 : vec3<f32>;
var<private> irradiance_1 : vec3<f32>;
var<private> ambientOcclusion_1 : f32;
var<private> directSpecular_1 : vec3<f32>;
var<private> indirectSpecular_1 : vec3<f32>;

// codes
fn interleavedGradientNoise ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn vogelDiskSample ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

}




@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_positionWorld : vec3<f32>,
	@location( 2 ) v_normalViewGeometry : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	let nodeConst0 = ( render.nodeUniform4 - v_positionView );
	shadowPositionWorld = v_positionWorld;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst1 = ( render.nodeUniform7 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform9 ) ) ), 1.0 ) ).xyz;
	let nodeConst2 = abs( nodeConst1 );
	nodeVar0 = 1.0;
	let nodeConst3 = max( max( nodeConst2.x, nodeConst2.y ), nodeConst2.z );

	if ( ( ( ( nodeConst3 - render.nodeUniform10 ) <= 0.0 ) && ( ( nodeConst3 - render.nodeUniform11 ) >= 0.0 ) ) ) {

		let nodeConst4 = ( - nodeConst3 );
		var nodeVar1 : f32 = ( ( ( render.nodeUniform11 + nodeConst4 ) * render.nodeUniform10 ) / ( ( render.nodeUniform10 - render.nodeUniform11 ) * nodeConst4 ) );
		nodeVar1 = ( nodeVar1 + render.nodeUniform12 );
		let nodeConst5 = normalize( nodeConst1 );
		let nodeConst6 = abs( nodeConst5 );

		if ( ( nodeConst6.x > nodeConst6.z ) ) {

			nodeVar2 = vec3<f32>( 0.0, 1.0, 0.0 );

		} else {

			nodeVar2 = vec3<f32>( 1.0, 0.0, 0.0 );

		}

		let nodeConst7 = normalize( cross( nodeConst5, nodeVar2 ) );
		let nodeConst8 = ( interleavedGradientNoise( fragCoord.xy ) * 6.28318530718 );
		let nodeConst9 = vogelDiskSample( 0, 5, nodeConst8 );
		let nodeConst10 = cross( nodeConst5, nodeConst7 );
		let nodeConst11 = ( render.nodeUniform14 / render.nodeUniform15.x );
		let nodeConst12 = ( nodeConst5 + ( ( ( nodeConst7 * vec3<f32>( nodeConst9.x ) ) + ( nodeConst10 * vec3<f32>( nodeConst9.y ) ) ) * vec3<f32>( nodeConst11 ) ) );
		nodeVar3 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, vec3<f32>( nodeConst12.x, ( - nodeConst12.y ), nodeConst12.z ), nodeVar1 );
		let nodeConst13 = vogelDiskSample( 1, 5, nodeConst8 );
		let nodeConst14 = ( nodeConst5 + ( ( ( nodeConst7 * vec3<f32>( nodeConst13.x ) ) + ( nodeConst10 * vec3<f32>( nodeConst13.y ) ) ) * vec3<f32>( nodeConst11 ) ) );
		nodeVar4 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, vec3<f32>( nodeConst14.x, ( - nodeConst14.y ), nodeConst14.z ), nodeVar1 );
		let nodeConst15 = vogelDiskSample( 2, 5, nodeConst8 );
		let nodeConst16 = ( nodeConst5 + ( ( ( nodeConst7 * vec3<f32>( nodeConst15.x ) ) + ( nodeConst10 * vec3<f32>( nodeConst15.y ) ) ) * vec3<f32>( nodeConst11 ) ) );
		nodeVar5 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, vec3<f32>( nodeConst16.x, ( - nodeConst16.y ), nodeConst16.z ), nodeVar1 );
		let nodeConst17 = vogelDiskSample( 3, 5, nodeConst8 );
		let nodeConst18 = ( nodeConst5 + ( ( ( nodeConst7 * vec3<f32>( nodeConst17.x ) ) + ( nodeConst10 * vec3<f32>( nodeConst17.y ) ) ) * vec3<f32>( nodeConst11 ) ) );
		nodeVar6 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, vec3<f32>( nodeConst18.x, ( - nodeConst18.y ), nodeConst18.z ), nodeVar1 );
		let nodeConst19 = vogelDiskSample( 4, 5, nodeConst8 );
		let nodeConst20 = ( nodeConst5 + ( ( ( nodeConst7 * vec3<f32>( nodeConst19.x ) ) + ( nodeConst10 * vec3<f32>( nodeConst19.y ) ) ) * vec3<f32>( nodeConst11 ) ) );
		nodeVar7 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, vec3<f32>( nodeConst20.x, ( - nodeConst20.y ), nodeConst20.z ), nodeVar1 );
		nodeVar0 = ( ( ( ( ( nodeVar3 + nodeVar4 ) + nodeVar5 ) + nodeVar6 ) + nodeVar7 ) * 0.2 );
		

	}

	nodeVar8 = mix( 1.0, nodeVar0, render.nodeUniform16 );

	if ( ( render.nodeUniform17 > 0.0 ) ) {

		let nodeConst21 = length( nodeConst0 );
		let nodeConst22 = ( nodeConst21 / render.nodeUniform17 );
		let nodeConst23 = clamp( ( 1.0 - ( ( ( nodeConst22 * nodeConst22 ) * nodeConst22 ) * nodeConst22 ) ), 0.0, 1.0 );
		nodeVar9 = ( ( 1.0 / max( pow( nodeConst21, render.nodeUniform18 ), 0.01 ) ) * ( nodeConst23 * nodeConst23 ) );

	} else {

		nodeVar9 = ( 1.0 / max( pow( length( nodeConst0 ), render.nodeUniform18 ), 0.01 ) );

	}

	directDiffuse = ( directDiffuse + ( vec3<f32>( clamp( dot( normalView, normalize( nodeConst0 ) ), 0.0, 1.0 ) ) * ( ( render.nodeUniform6 * vec3<f32>( nodeVar8 ) ) * vec3<f32>( nodeVar9 ) ) ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	indirectDiffuse = ( indirectDiffuse + ( irradiance * vec3<f32>( ambientOcclusion ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	EmissiveColor = outgoingLight;
	directDiffuse_1 = vec3<f32>( 0.0, 0.0, 0.0 );
	shadowPositionWorld = v_positionWorld;
	let nodeConst24 = ( render.nodeUniform22 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform23 ) ) ), 1.0 ) );
	let nodeConst25 = ( nodeConst24.xyz / vec3<f32>( nodeConst24.w ) );
	let nodeConst26 = vec3<f32>( nodeConst25.x, ( 1.0 - nodeConst25.y ), ( nodeConst25.z + render.nodeUniform24 ) );

	if ( ( ( ( ( ( nodeConst26.x >= 0.0 ) && ( nodeConst26.x <= 1.0 ) ) && ( nodeConst26.y >= 0.0 ) ) && ( nodeConst26.y <= 1.0 ) ) && ( nodeConst26.z <= 1.0 ) ) ) {

		let nodeConst27 = ( interleavedGradientNoise( fragCoord.xy ) * 6.28318530718 );
		let nodeConst28 = ( render.nodeUniform26 * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform27 ).x );
		let nodeConst29 = ( nodeConst26.xy + ( vogelDiskSample( 0, 5, nodeConst27 ) * vec2<f32>( nodeConst28 ) ) );
		nodeVar11 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, nodeConst29, nodeConst26.z );
		let nodeConst30 = ( nodeConst26.xy + ( vogelDiskSample( 1, 5, nodeConst27 ) * vec2<f32>( nodeConst28 ) ) );
		nodeVar12 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, nodeConst30, nodeConst26.z );
		let nodeConst31 = ( nodeConst26.xy + ( vogelDiskSample( 2, 5, nodeConst27 ) * vec2<f32>( nodeConst28 ) ) );
		nodeVar13 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, nodeConst31, nodeConst26.z );
		let nodeConst32 = ( nodeConst26.xy + ( vogelDiskSample( 3, 5, nodeConst27 ) * vec2<f32>( nodeConst28 ) ) );
		nodeVar14 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, nodeConst32, nodeConst26.z );
		let nodeConst33 = ( nodeConst26.xy + ( vogelDiskSample( 4, 5, nodeConst27 ) * vec2<f32>( nodeConst28 ) ) );
		nodeVar15 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, nodeConst33, nodeConst26.z );
		nodeVar10 = ( ( ( ( ( nodeVar11 + nodeVar12 ) + nodeVar13 ) + nodeVar14 ) + nodeVar15 ) * 0.2 );

	} else {

		nodeVar10 = 1.0;

	}

	nodeVar16 = mix( 1.0, nodeVar10, render.nodeUniform28 );
	directDiffuse_1 = ( directDiffuse_1 + ( ( vec3<f32>( clamp( dot( normalView, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform19 - render.nodeUniform20 ), 0.0 ) ).xyz ) ), 0.0, 1.0 ) ) * ( render.nodeUniform21 * vec3<f32>( nodeVar16 ) ) ) * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	indirectDiffuse_1 = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance_1 = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse_1 = ( vec4<f32>( indirectDiffuse_1, 1.0 ) + ( vec4<f32>( irradiance_1, 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	ambientOcclusion_1 = 1.0;
	indirectDiffuse_1 = ( indirectDiffuse_1 * vec3<f32>( ambientOcclusion_1 ) );
	totalDiffuse = ( directDiffuse_1 + indirectDiffuse_1 );
	directSpecular_1 = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular_1 = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular_1 + indirectSpecular_1 );
	outgoingLight = ( totalDiffuse + totalSpecular );
	let nodeConst34 = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst34;

	// result

	output.color = nodeConst34;

	return output;

}
