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
@binding( 2 ) @group( 1 ) var nodeUniform13 : texture_depth_2d;
@binding( 3 ) @group( 1 ) var nodeUniform20_sampler : sampler_comparison;
@binding( 4 ) @group( 1 ) var nodeUniform20 : texture_depth_2d;
@binding( 5 ) @group( 1 ) var nodeUniform29_sampler : sampler_comparison;
@binding( 6 ) @group( 1 ) var nodeUniform29 : texture_depth_cube;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform6 : mat3x3<f32>,
	nodeUniform9 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform8 : vec3<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform10 : mat4x4<f32>,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : vec2<f32>,
	nodeUniform16 : f32,
	nodeUniform17 : mat4x4<f32>,
	nodeUniform18 : f32,
	nodeUniform19 : f32,
	nodeUniform21 : f32,
	nodeUniform22 : vec2<f32>,
	nodeUniform23 : f32,
	nodeUniform24 : mat4x4<f32>,
	nodeUniform27 : f32,
	nodeUniform26 : f32,
	nodeUniform25 : f32,
	nodeUniform28 : f32,
	nodeUniform30 : f32,
	nodeUniform31 : vec2<f32>,
	nodeUniform32 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> shadowMask : f32;
var<private> Output : vec4<f32>;
var<private> irradiance : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> nodeVar0 : f32;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn interleavedGradientNoise ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn vogelDiskSample ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

}




@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	shadowMask = 1.0;
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	irradiance = ( irradiance + render.nodeUniform2 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	irradiance = ( irradiance + mix( render.nodeUniform3, render.nodeUniform4, ( ( dot( normalWorld, normalize( render.nodeUniform8 ) ) * 0.5 ) + 0.5 ) ) );
	shadowPositionWorld = v_positionWorld;
	let nodeConst0 = ( render.nodeUniform10 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform11 ) ) ), 1.0 ) );
	let nodeConst1 = ( nodeConst0.xyz / vec3<f32>( nodeConst0.w ) );
	let nodeConst2 = vec3<f32>( nodeConst1.x, ( 1.0 - nodeConst1.y ), ( nodeConst1.z + render.nodeUniform12 ) );

	if ( ( ( ( ( ( nodeConst2.x >= 0.0 ) && ( nodeConst2.x <= 1.0 ) ) && ( nodeConst2.y >= 0.0 ) ) && ( nodeConst2.y <= 1.0 ) ) && ( nodeConst2.z <= 1.0 ) ) ) {

		let nodeConst3 = ( interleavedGradientNoise( fragCoord.xy ) * 6.28318530718 );
		let nodeConst4 = ( render.nodeUniform14 * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform15 ).x );
		let nodeConst5 = ( nodeConst2.xy + ( vogelDiskSample( 0, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar1 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, nodeConst5, nodeConst2.z );
		let nodeConst6 = ( nodeConst2.xy + ( vogelDiskSample( 1, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar2 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, nodeConst6, nodeConst2.z );
		let nodeConst7 = ( nodeConst2.xy + ( vogelDiskSample( 2, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar3 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, nodeConst7, nodeConst2.z );
		let nodeConst8 = ( nodeConst2.xy + ( vogelDiskSample( 3, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar4 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, nodeConst8, nodeConst2.z );
		let nodeConst9 = ( nodeConst2.xy + ( vogelDiskSample( 4, 5, nodeConst3 ) * vec2<f32>( nodeConst4 ) ) );
		nodeVar5 = textureSampleCompare( nodeUniform13, nodeUniform13_sampler, nodeConst9, nodeConst2.z );
		nodeVar0 = ( ( ( ( ( nodeVar1 + nodeVar2 ) + nodeVar3 ) + nodeVar4 ) + nodeVar5 ) * 0.2 );

	} else {

		nodeVar0 = 1.0;

	}

	nodeVar6 = mix( 1.0, nodeVar0, render.nodeUniform16 );
	shadowMask = ( shadowMask * nodeVar6 );
	shadowPositionWorld = v_positionWorld;
	let nodeConst10 = ( render.nodeUniform17 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform18 ) ) ), 1.0 ) );
	let nodeConst11 = ( nodeConst10.xyz / vec3<f32>( nodeConst10.w ) );
	let nodeConst12 = vec3<f32>( nodeConst11.x, ( 1.0 - nodeConst11.y ), ( nodeConst11.z + render.nodeUniform19 ) );

	if ( ( ( ( ( ( nodeConst12.x >= 0.0 ) && ( nodeConst12.x <= 1.0 ) ) && ( nodeConst12.y >= 0.0 ) ) && ( nodeConst12.y <= 1.0 ) ) && ( nodeConst12.z <= 1.0 ) ) ) {

		let nodeConst13 = ( interleavedGradientNoise( fragCoord.xy ) * 6.28318530718 );
		let nodeConst14 = ( render.nodeUniform21 * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform22 ).x );
		let nodeConst15 = ( nodeConst12.xy + ( vogelDiskSample( 0, 5, nodeConst13 ) * vec2<f32>( nodeConst14 ) ) );
		nodeVar8 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst15, nodeConst12.z );
		let nodeConst16 = ( nodeConst12.xy + ( vogelDiskSample( 1, 5, nodeConst13 ) * vec2<f32>( nodeConst14 ) ) );
		nodeVar9 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst16, nodeConst12.z );
		let nodeConst17 = ( nodeConst12.xy + ( vogelDiskSample( 2, 5, nodeConst13 ) * vec2<f32>( nodeConst14 ) ) );
		nodeVar10 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst17, nodeConst12.z );
		let nodeConst18 = ( nodeConst12.xy + ( vogelDiskSample( 3, 5, nodeConst13 ) * vec2<f32>( nodeConst14 ) ) );
		nodeVar11 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst18, nodeConst12.z );
		let nodeConst19 = ( nodeConst12.xy + ( vogelDiskSample( 4, 5, nodeConst13 ) * vec2<f32>( nodeConst14 ) ) );
		nodeVar12 = textureSampleCompare( nodeUniform20, nodeUniform20_sampler, nodeConst19, nodeConst12.z );
		nodeVar7 = ( ( ( ( ( nodeVar8 + nodeVar9 ) + nodeVar10 ) + nodeVar11 ) + nodeVar12 ) * 0.2 );

	} else {

		nodeVar7 = 1.0;

	}

	nodeVar13 = mix( 1.0, nodeVar7, render.nodeUniform23 );
	shadowMask = ( shadowMask * nodeVar13 );
	shadowPositionWorld = v_positionWorld;
	let nodeConst20 = ( render.nodeUniform24 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform25 ) ) ), 1.0 ) ).xyz;
	let nodeConst21 = abs( nodeConst20 );
	nodeVar14 = 1.0;
	let nodeConst22 = max( max( nodeConst21.x, nodeConst21.y ), nodeConst21.z );

	if ( ( ( ( nodeConst22 - render.nodeUniform26 ) <= 0.0 ) && ( ( nodeConst22 - render.nodeUniform27 ) >= 0.0 ) ) ) {

		let nodeConst23 = ( - nodeConst22 );
		var nodeVar15 : f32 = ( ( ( render.nodeUniform27 + nodeConst23 ) * render.nodeUniform26 ) / ( ( render.nodeUniform26 - render.nodeUniform27 ) * nodeConst23 ) );
		nodeVar15 = ( nodeVar15 + render.nodeUniform28 );
		let nodeConst24 = normalize( nodeConst20 );
		let nodeConst25 = abs( nodeConst24 );

		if ( ( nodeConst25.x > nodeConst25.z ) ) {

			nodeVar16 = vec3<f32>( 0.0, 1.0, 0.0 );

		} else {

			nodeVar16 = vec3<f32>( 1.0, 0.0, 0.0 );

		}

		let nodeConst26 = normalize( cross( nodeConst24, nodeVar16 ) );
		let nodeConst27 = ( interleavedGradientNoise( fragCoord.xy ) * 6.28318530718 );
		let nodeConst28 = vogelDiskSample( 0, 5, nodeConst27 );
		let nodeConst29 = cross( nodeConst24, nodeConst26 );
		let nodeConst30 = ( render.nodeUniform30 / render.nodeUniform31.x );
		let nodeConst31 = ( nodeConst24 + ( ( ( nodeConst26 * vec3<f32>( nodeConst28.x ) ) + ( nodeConst29 * vec3<f32>( nodeConst28.y ) ) ) * vec3<f32>( nodeConst30 ) ) );
		nodeVar17 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, vec3<f32>( nodeConst31.x, ( - nodeConst31.y ), nodeConst31.z ), nodeVar15 );
		let nodeConst32 = vogelDiskSample( 1, 5, nodeConst27 );
		let nodeConst33 = ( nodeConst24 + ( ( ( nodeConst26 * vec3<f32>( nodeConst32.x ) ) + ( nodeConst29 * vec3<f32>( nodeConst32.y ) ) ) * vec3<f32>( nodeConst30 ) ) );
		nodeVar18 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, vec3<f32>( nodeConst33.x, ( - nodeConst33.y ), nodeConst33.z ), nodeVar15 );
		let nodeConst34 = vogelDiskSample( 2, 5, nodeConst27 );
		let nodeConst35 = ( nodeConst24 + ( ( ( nodeConst26 * vec3<f32>( nodeConst34.x ) ) + ( nodeConst29 * vec3<f32>( nodeConst34.y ) ) ) * vec3<f32>( nodeConst30 ) ) );
		nodeVar19 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, vec3<f32>( nodeConst35.x, ( - nodeConst35.y ), nodeConst35.z ), nodeVar15 );
		let nodeConst36 = vogelDiskSample( 3, 5, nodeConst27 );
		let nodeConst37 = ( nodeConst24 + ( ( ( nodeConst26 * vec3<f32>( nodeConst36.x ) ) + ( nodeConst29 * vec3<f32>( nodeConst36.y ) ) ) * vec3<f32>( nodeConst30 ) ) );
		nodeVar20 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, vec3<f32>( nodeConst37.x, ( - nodeConst37.y ), nodeConst37.z ), nodeVar15 );
		let nodeConst38 = vogelDiskSample( 4, 5, nodeConst27 );
		let nodeConst39 = ( nodeConst24 + ( ( ( nodeConst26 * vec3<f32>( nodeConst38.x ) ) + ( nodeConst29 * vec3<f32>( nodeConst38.y ) ) ) * vec3<f32>( nodeConst30 ) ) );
		nodeVar21 = textureSampleCompare( nodeUniform29, nodeUniform29_sampler, vec3<f32>( nodeConst39.x, ( - nodeConst39.y ), nodeConst39.z ), nodeVar15 );
		nodeVar14 = ( ( ( ( ( nodeVar17 + nodeVar18 ) + nodeVar19 ) + nodeVar20 ) + nodeVar21 ) * 0.2 );
		

	}

	nodeVar22 = mix( 1.0, nodeVar14, render.nodeUniform32 );
	shadowMask = ( shadowMask * nodeVar22 );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	DiffuseColor.w = ( DiffuseColor.w * ( 1.0 - shadowMask ) );
	outgoingLight = DiffuseColor.xyz;
	let nodeConst40 = max( vec4<f32>( outgoingLight, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst40;

	// result

	output.color = nodeConst40;

	return output;

}
