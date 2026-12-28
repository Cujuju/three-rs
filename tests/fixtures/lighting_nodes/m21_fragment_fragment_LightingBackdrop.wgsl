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
@binding( 1 ) @group( 1 ) var nodeUniform14_sampler : sampler_comparison;
@binding( 2 ) @group( 1 ) var nodeUniform14 : texture_depth_2d;
@binding( 3 ) @group( 1 ) var nodeUniform25_sampler : sampler_comparison;
@binding( 4 ) @group( 1 ) var nodeUniform25 : texture_depth_cube;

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
	nodeUniform9 : vec3<f32>,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : vec3<f32>,
	nodeUniform11 : mat4x4<f32>,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : vec2<f32>,
	nodeUniform17 : f32,
	nodeUniform19 : vec3<f32>,
	nodeUniform29 : f32,
	nodeUniform30 : f32,
	nodeUniform18 : vec3<f32>,
	nodeUniform20 : mat4x4<f32>,
	nodeUniform23 : f32,
	nodeUniform22 : f32,
	nodeUniform21 : f32,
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
var<private> Output : vec4<f32>;
var<private> directDiffuse : vec3<f32>;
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
var<private> indirectDiffuse : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> directDiffuse_1 : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar9 : vec3<f32>;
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
var<private> totalSpecular : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> iblIrradiance : vec3<f32>;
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
	EmissiveColor = ( object.nodeUniform2 * vec3<f32>( object.nodeUniform3 ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	shadowPositionWorld = v_positionWorld;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst0 = ( render.nodeUniform11 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform12 ) ) ), 1.0 ) );
	let nodeConst1 = ( nodeConst0.xyz / vec3<f32>( nodeConst0.w ) );
	let nodeConst2 = vec3<f32>( nodeConst1.x, ( 1.0 - nodeConst1.y ), ( nodeConst1.z + render.nodeUniform13 ) );

	if ( ( ( ( ( ( nodeConst2.x >= 0.0 ) && ( nodeConst2.x <= 1.0 ) ) && ( nodeConst2.y >= 0.0 ) ) && ( nodeConst2.y <= 1.0 ) ) && ( nodeConst2.z <= 1.0 ) ) ) {

		let nodeConst3 = ( interleavedGradientNoise( fragCoord.xy ) * 6.28318530718 );
		let nodeConst4 = ( render.nodeUniform15 * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform16 ).x );
		let nodeConst5 = ( nodeConst2.xy + ( vogelDiskSample( 0, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar1 = textureSampleCompare( nodeUniform14, nodeUniform14_sampler, nodeConst5, nodeConst2.z );
		let nodeConst6 = ( nodeConst2.xy + ( vogelDiskSample( 1, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar2 = textureSampleCompare( nodeUniform14, nodeUniform14_sampler, nodeConst6, nodeConst2.z );
		let nodeConst7 = ( nodeConst2.xy + ( vogelDiskSample( 2, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar3 = textureSampleCompare( nodeUniform14, nodeUniform14_sampler, nodeConst7, nodeConst2.z );
		let nodeConst8 = ( nodeConst2.xy + ( vogelDiskSample( 3, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar4 = textureSampleCompare( nodeUniform14, nodeUniform14_sampler, nodeConst8, nodeConst2.z );
		let nodeConst9 = ( nodeConst2.xy + ( vogelDiskSample( 4, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar5 = textureSampleCompare( nodeUniform14, nodeUniform14_sampler, nodeConst9, nodeConst2.z );
		nodeVar0 = ( ( ( ( ( nodeVar1 + nodeVar2 ) + nodeVar3 ) + nodeVar4 ) + nodeVar5 ) * 0.2 );

	} else {

		nodeVar0 = 1.0;

	}

	nodeVar6 = mix( 1.0, nodeVar0, render.nodeUniform17 );
	directDiffuse = ( directDiffuse + ( ( vec3<f32>( clamp( dot( normalView, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform7 - render.nodeUniform8 ), 0.0 ) ).xyz ) ), 0.0, 1.0 ) ) * ( render.nodeUniform9 * vec3<f32>( nodeVar6 ) ) ) * ( DiffuseColor.xyz * vec3<f32>( 0.3183098861837907 ) ) ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + ( vec4<f32>( irradiance, 1.0 ) * ( DiffuseColor * vec4<f32>( 0.3183098861837907 ) ) ) ).xyz;
	ambientOcclusion = 1.0;
	indirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );
	directDiffuse_1 = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst10 = ( render.nodeUniform18 - v_positionView );
	shadowPositionWorld = v_positionWorld;
	let nodeConst11 = ( render.nodeUniform20 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform21 ) ) ), 1.0 ) ).xyz;
	let nodeConst12 = abs( nodeConst11 );
	nodeVar7 = 1.0;
	let nodeConst13 = max( max( nodeConst12.x, nodeConst12.y ), nodeConst12.z );

	if ( ( ( ( nodeConst13 - render.nodeUniform22 ) <= 0.0 ) && ( ( nodeConst13 - render.nodeUniform23 ) >= 0.0 ) ) ) {

		let nodeConst14 = ( - nodeConst13 );
		var nodeVar8 : f32 = ( ( ( render.nodeUniform23 + nodeConst14 ) * render.nodeUniform22 ) / ( ( render.nodeUniform22 - render.nodeUniform23 ) * nodeConst14 ) );
		nodeVar8 = ( nodeVar8 + render.nodeUniform24 );
		let nodeConst15 = normalize( nodeConst11 );
		let nodeConst16 = abs( nodeConst15 );

		if ( ( nodeConst16.x > nodeConst16.z ) ) {

			nodeVar9 = vec3<f32>( 0.0, 1.0, 0.0 );

		} else {

			nodeVar9 = vec3<f32>( 1.0, 0.0, 0.0 );

		}

		let nodeConst17 = normalize( cross( nodeConst15, nodeVar9 ) );
		let nodeConst18 = ( interleavedGradientNoise( fragCoord.xy ) * 6.28318530718 );
		let nodeConst19 = vogelDiskSample( 0, 5, nodeConst18 );
		let nodeConst20 = cross( nodeConst15, nodeConst17 );
		let nodeConst21 = ( render.nodeUniform26 / render.nodeUniform27.x );
		let nodeConst22 = ( nodeConst15 + ( ( ( nodeConst17 * vec3<f32>( nodeConst19.x ) ) + ( nodeConst20 * vec3<f32>( nodeConst19.y ) ) ) * vec3<f32>( nodeConst21 ) ) );
		nodeVar10 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, vec3<f32>( nodeConst22.x, ( - nodeConst22.y ), nodeConst22.z ), nodeVar8 );
		let nodeConst23 = vogelDiskSample( 1, 5, nodeConst18 );
		let nodeConst24 = ( nodeConst15 + ( ( ( nodeConst17 * vec3<f32>( nodeConst23.x ) ) + ( nodeConst20 * vec3<f32>( nodeConst23.y ) ) ) * vec3<f32>( nodeConst21 ) ) );
		nodeVar11 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, vec3<f32>( nodeConst24.x, ( - nodeConst24.y ), nodeConst24.z ), nodeVar8 );
		let nodeConst25 = vogelDiskSample( 2, 5, nodeConst18 );
		let nodeConst26 = ( nodeConst15 + ( ( ( nodeConst17 * vec3<f32>( nodeConst25.x ) ) + ( nodeConst20 * vec3<f32>( nodeConst25.y ) ) ) * vec3<f32>( nodeConst21 ) ) );
		nodeVar12 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, vec3<f32>( nodeConst26.x, ( - nodeConst26.y ), nodeConst26.z ), nodeVar8 );
		let nodeConst27 = vogelDiskSample( 3, 5, nodeConst18 );
		let nodeConst28 = ( nodeConst15 + ( ( ( nodeConst17 * vec3<f32>( nodeConst27.x ) ) + ( nodeConst20 * vec3<f32>( nodeConst27.y ) ) ) * vec3<f32>( nodeConst21 ) ) );
		nodeVar13 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, vec3<f32>( nodeConst28.x, ( - nodeConst28.y ), nodeConst28.z ), nodeVar8 );
		let nodeConst29 = vogelDiskSample( 4, 5, nodeConst18 );
		let nodeConst30 = ( nodeConst15 + ( ( ( nodeConst17 * vec3<f32>( nodeConst29.x ) ) + ( nodeConst20 * vec3<f32>( nodeConst29.y ) ) ) * vec3<f32>( nodeConst21 ) ) );
		nodeVar14 = textureSampleCompare( nodeUniform25, nodeUniform25_sampler, vec3<f32>( nodeConst30.x, ( - nodeConst30.y ), nodeConst30.z ), nodeVar8 );
		nodeVar7 = ( ( ( ( ( nodeVar10 + nodeVar11 ) + nodeVar12 ) + nodeVar13 ) + nodeVar14 ) * 0.2 );
		

	}

	nodeVar15 = mix( 1.0, nodeVar7, render.nodeUniform28 );

	if ( ( render.nodeUniform29 > 0.0 ) ) {

		let nodeConst31 = length( nodeConst10 );
		let nodeConst32 = ( nodeConst31 / render.nodeUniform29 );
		let nodeConst33 = clamp( ( 1.0 - ( ( ( nodeConst32 * nodeConst32 ) * nodeConst32 ) * nodeConst32 ) ), 0.0, 1.0 );
		nodeVar16 = ( ( 1.0 / max( pow( nodeConst31, render.nodeUniform30 ), 0.01 ) ) * ( nodeConst33 * nodeConst33 ) );

	} else {

		nodeVar16 = ( 1.0 / max( pow( length( nodeConst10 ), render.nodeUniform30 ), 0.01 ) );

	}

	directDiffuse_1 = ( directDiffuse_1 + ( vec3<f32>( clamp( dot( normalView, normalize( nodeConst10 ) ), 0.0, 1.0 ) ) * ( ( render.nodeUniform19 * vec3<f32>( nodeVar15 ) ) * vec3<f32>( nodeVar16 ) ) ) );
	indirectDiffuse_1 = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance_1 = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion_1 = 1.0;
	indirectDiffuse_1 = ( indirectDiffuse_1 + ( irradiance_1 * vec3<f32>( ambientOcclusion_1 ) ) );
	totalDiffuse = ( directDiffuse_1 + indirectDiffuse_1 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	totalDiffuse = mix( ( directDiffuse + indirectDiffuse ), outgoingLight, 0.5 );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	iblIrradiance = vec3<f32>( 0.0, 0.0, 0.0 );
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
