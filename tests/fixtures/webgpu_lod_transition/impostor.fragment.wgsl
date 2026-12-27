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
@binding( 1 ) @group( 1 ) var nodeUniform9_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform9 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform21_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform21 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform24_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform24 : texture_2d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform36_sampler : sampler_comparison;
@binding( 10 ) @group( 1 ) var nodeUniform36 : texture_depth_2d;

struct nodeUniform10Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 3 ) @group( 1 )
var<uniform> nodeUniform10 : nodeUniform10Struct;

struct nodeUniform11Struct {
	value : array< vec4<f32>, 3 >
};
@binding( 4 ) @group( 1 )
var<uniform> nodeUniform11 : nodeUniform11Struct;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform7 : f32,
	lodTransition : f32,
	nodeUniform12 : vec2<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : mat3x3<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform20 : f32,
	nodeUniform23 : mat3x3<f32>,
	nodeUniform25 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform32 : vec3<f32>,
	nodeUniform30 : vec3<f32>,
	nodeUniform31 : vec3<f32>,
	cameraWorldMatrix : mat4x4<f32>,
	nodeUniform33 : mat4x4<f32>,
	nodeUniform34 : f32,
	nodeUniform35 : f32,
	nodeUniform37 : f32,
	nodeUniform38 : vec2<f32>,
	nodeUniform39 : f32,
	nodeUniform40 : vec3<f32>,
	nodeUniform41 : f32,
	nodeUniform42 : f32,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> nodeVar9 : bool;
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> Metalness : f32;
var<private> Roughness : f32;
var<private> normalViewGeometry : vec3<f32>;
var<private> SpecularColor : vec3<f32>;
var<private> SpecularColorBlended : vec3<f32>;
var<private> SpecularF90 : f32;
var<private> DiffuseContribution : vec3<f32>;
var<private> EmissiveColor : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> normalView : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> totalScatteringDielectric : vec3<f32>;
var<private> irradiance : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> radiance : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> nodeVar31 : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> nodeVar32 : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> nodeVar33 : vec4<f32>;

// codes
fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
fn fn126 ( specularColor : vec3<f32>, specularF90 : f32, dfg : vec2<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( ( specularColor * vec3<f32>( dfg.x ) ) + vec3<f32>( ( specularF90 * dfg.y ) ) );
	let nodeConst1 = ( specularColor + ( ( vec3<f32>( 1.0 ) - specularColor ) * vec3<f32>( 0.047619 ) ) );
	let nodeConst2 = ( 1.0 - ( dfg.x + dfg.y ) );

	return ( nodeConst0 + ( ( ( nodeConst0 * nodeConst1 ) / ( vec3<f32>( 1.0 ) - ( vec3<f32>( nodeConst2 ) * nodeConst1 ) ) ) * vec3<f32>( nodeConst2 ) ) );

}


fn fn35 ( sampleIndex : i32, samplesCount : i32, phi : f32 ) -> vec2<f32> {

	

	let nodeConst0 = ( ( f32( sampleIndex ) * 2.399963229728653 ) + phi );

	return ( vec2<f32>( cos( nodeConst0 ), sin( nodeConst0 ) ) * vec2<f32>( sqrt( ( ( f32( sampleIndex ) + 0.5 ) / f32( samplesCount ) ) ) ) );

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
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@location( 3 ) v_normalViewGeometry : vec3<f32>,
	@location( 4 ) vImpostorTile : vec4<f32>,
	@location( 5 ) vImpostorUv : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code


	if ( ( object.lodTransition >= 0.0 ) ) {

		let nodeConst11 = fn33( fragCoord.xy );
		nodeVar9 = ( nodeConst11 < object.lodTransition );

	} else {

		let nodeConst11 = fn33( fragCoord.xy );
		nodeVar9 = ( nodeConst11 >= ( object.lodTransition + 1.0 ) );

	}


	if ( ( ! nodeVar9 ) ) {

		discard;
		

	}

	let nodeConst12 = floor( ( vImpostorTile.x + 0.5 ) );
	let nodeConst13 = min( floor( vImpostorTile.z ), 2.0 );
	let nodeConst14 = ( 0.5 - ( ( vImpostorTile.w - nodeUniform10.value[ i32( nodeConst13 ) ].x ) / ( nodeUniform11.value[ i32( nodeConst13 ) ].x * 2.0 ) ) );
	let nodeConst15 = ( vec2<f32>( 0.5, 0.5 ) / object.nodeUniform12 );
	let nodeConst16 = clamp( vec2<f32>( vImpostorUv.x, nodeConst14 ), nodeConst15, ( vec2<f32>( 1.0, 1.0 ) - nodeConst15 ) );
	let nodeConst17 = ( vec2<f32>( 1.0, ( -0.5 / nodeUniform11.value[ i32( nodeConst13 ) ].x ) ) / vec2<f32>( 8.0, 3.0 ) );
	let nodeConst18 = ( vec2<f32>( dpdx( vImpostorUv.x ), dpdx( vImpostorTile.w ) ) * nodeConst17 );
	let nodeConst19 = ( vec2<f32>( - dpdy( vImpostorUv.x ), - dpdy( vImpostorTile.w ) ) * nodeConst17 );
	nodeVar10 = textureSampleGrad( nodeUniform9, nodeUniform9_sampler, ( ( vec2<f32>( nodeConst12, nodeConst13 ) + nodeConst16 ) / vec2<f32>( 8.0, 3.0 ) ), nodeConst18, nodeConst19 );
	let nodeConst20 = ( step( 0.0, nodeConst14 ) * step( nodeConst14, 1.0 ) );
	let nodeConst21 = ( nodeVar10.w * nodeConst20 );
	let nodeConst22 = fract( vImpostorTile.z );
	let nodeConst23 = ( ( nodeConst21 * ( 1.0 - vImpostorTile.y ) ) * ( 1.0 - nodeConst22 ) );
	nodeVar11 = textureSampleGrad( nodeUniform9, nodeUniform9_sampler, ( ( vec2<f32>( tsl_mod_float( ( nodeConst12 + 1.0 ), 8.0 ), nodeConst13 ) + nodeConst16 ) / vec2<f32>( 8.0, 3.0 ) ), nodeConst18, nodeConst19 );
	let nodeConst24 = ( nodeVar11.w * nodeConst20 );
	let nodeConst25 = ( ( nodeConst24 * vImpostorTile.y ) * ( 1.0 - nodeConst22 ) );
	let nodeConst26 = floor( ( vImpostorTile.x + 0.5 ) );
	let nodeConst27 = min( ( floor( vImpostorTile.z ) + 1.0 ), 2.0 );
	let nodeConst28 = ( 0.5 - ( ( vImpostorTile.w - nodeUniform10.value[ i32( nodeConst27 ) ].x ) / ( nodeUniform11.value[ i32( nodeConst27 ) ].x * 2.0 ) ) );
	let nodeConst29 = ( vec2<f32>( 0.5, 0.5 ) / object.nodeUniform12 );
	let nodeConst30 = clamp( vec2<f32>( vImpostorUv.x, nodeConst28 ), nodeConst29, ( vec2<f32>( 1.0, 1.0 ) - nodeConst29 ) );
	let nodeConst31 = ( vec2<f32>( 1.0, ( -0.5 / nodeUniform11.value[ i32( nodeConst27 ) ].x ) ) / vec2<f32>( 8.0, 3.0 ) );
	let nodeConst32 = ( vec2<f32>( dpdx( vImpostorUv.x ), dpdx( vImpostorTile.w ) ) * nodeConst31 );
	let nodeConst33 = ( vec2<f32>( - dpdy( vImpostorUv.x ), - dpdy( vImpostorTile.w ) ) * nodeConst31 );
	nodeVar12 = textureSampleGrad( nodeUniform9, nodeUniform9_sampler, ( ( vec2<f32>( nodeConst26, nodeConst27 ) + nodeConst30 ) / vec2<f32>( 8.0, 3.0 ) ), nodeConst32, nodeConst33 );
	let nodeConst34 = ( step( 0.0, nodeConst28 ) * step( nodeConst28, 1.0 ) );
	let nodeConst35 = ( nodeVar12.w * nodeConst34 );
	let nodeConst36 = ( ( nodeConst35 * ( 1.0 - vImpostorTile.y ) ) * nodeConst22 );
	nodeVar13 = textureSampleGrad( nodeUniform9, nodeUniform9_sampler, ( ( vec2<f32>( tsl_mod_float( ( nodeConst26 + 1.0 ), 8.0 ), nodeConst27 ) + nodeConst30 ) / vec2<f32>( 8.0, 3.0 ) ), nodeConst32, nodeConst33 );
	let nodeConst37 = ( nodeVar13.w * nodeConst34 );
	let nodeConst38 = ( ( nodeConst37 * vImpostorTile.y ) * nodeConst22 );
	let nodeConst39 = ( ( ( nodeConst23 + nodeConst25 ) + nodeConst36 ) + nodeConst38 );
	let nodeConst40 = vec4<f32>( ( ( ( ( ( nodeVar10 * vec4<f32>( nodeConst23 ) ) + ( nodeVar11 * vec4<f32>( nodeConst25 ) ) ) + ( nodeVar12 * vec4<f32>( nodeConst36 ) ) ) + ( nodeVar13 * vec4<f32>( nodeConst38 ) ) ) / vec4<f32>( max( nodeConst39, 0.0001 ) ) ).xyz, mix( nodeConst39, mix( max( nodeConst21, nodeConst24 ), max( nodeConst35, nodeConst37 ), nodeConst22 ), 0.5 ) );
	DiffuseColor = vec4<f32>( mix( nodeConst40.xyz, vec3<f32>( 0.05126945836711539, 0.16202937562896222, 0.6866853124288864 ), object.nodeUniform13 ), nodeConst40.w );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform14 );
	DiffuseColor.w = smoothstep( object.nodeUniform15, ( object.nodeUniform15 + fwidth( DiffuseColor.w ) ), DiffuseColor.w );

	if ( ( DiffuseColor.w <= 0.0 ) ) {

		discard;
		

	}

	Metalness = object.nodeUniform16;
	normalViewGeometry = normalize( v_normalViewGeometry );
	let nodeConst41 = max( abs( dpdx( normalViewGeometry ) ), abs( - dpdy( normalViewGeometry ) ) );
	Roughness = min( ( max( object.nodeUniform17, 0.045 ) + max( max( nodeConst41.x, nodeConst41.y ), nodeConst41.z ) ), 1.0 );
	SpecularColor = vec3<f32>( 0.04, 0.04, 0.04 );
	SpecularColorBlended = mix( vec3<f32>( 0.04, 0.04, 0.04 ), DiffuseColor.xyz, Metalness );
	SpecularF90 = 1.0;
	DiffuseContribution = ( DiffuseColor.xyz * vec3<f32>( ( 1.0 - object.nodeUniform16 ) ) );
	EmissiveColor = ( object.nodeUniform19 * vec3<f32>( object.nodeUniform20 ) );
	let nodeConst42 = floor( ( vImpostorTile.x + 0.5 ) );
	let nodeConst43 = min( floor( vImpostorTile.z ), 2.0 );
	let nodeConst44 = ( 0.5 - ( ( vImpostorTile.w - nodeUniform10.value[ i32( nodeConst43 ) ].x ) / ( nodeUniform11.value[ i32( nodeConst43 ) ].x * 2.0 ) ) );
	let nodeConst45 = ( vec2<f32>( 0.5, 0.5 ) / object.nodeUniform12 );
	let nodeConst46 = clamp( vec2<f32>( vImpostorUv.x, nodeConst44 ), nodeConst45, ( vec2<f32>( 1.0, 1.0 ) - nodeConst45 ) );
	let nodeConst47 = ( ( vec2<f32>( nodeConst42, nodeConst43 ) + nodeConst46 ) / vec2<f32>( 8.0, 3.0 ) );
	let nodeConst48 = ( vec2<f32>( 1.0, ( -0.5 / nodeUniform11.value[ i32( nodeConst43 ) ].x ) ) / vec2<f32>( 8.0, 3.0 ) );
	let nodeConst49 = ( vec2<f32>( dpdx( vImpostorUv.x ), dpdx( vImpostorTile.w ) ) * nodeConst48 );
	let nodeConst50 = ( vec2<f32>( - dpdy( vImpostorUv.x ), - dpdy( vImpostorTile.w ) ) * nodeConst48 );
	nodeVar14 = textureSampleGrad( nodeUniform24, nodeUniform24_sampler, nodeConst47, nodeConst49, nodeConst50 );
	nodeVar15 = textureSampleGrad( nodeUniform9, nodeUniform9_sampler, nodeConst47, nodeConst49, nodeConst50 );
	let nodeConst51 = ( step( 0.0, nodeConst44 ) * step( nodeConst44, 1.0 ) );
	let nodeConst52 = fract( vImpostorTile.z );
	let nodeConst53 = ( ( ( nodeVar15.w * nodeConst51 ) * ( 1.0 - vImpostorTile.y ) ) * ( 1.0 - nodeConst52 ) );
	let nodeConst54 = ( ( vec2<f32>( tsl_mod_float( ( nodeConst42 + 1.0 ), 8.0 ), nodeConst43 ) + nodeConst46 ) / vec2<f32>( 8.0, 3.0 ) );
	nodeVar16 = textureSampleGrad( nodeUniform24, nodeUniform24_sampler, nodeConst54, nodeConst49, nodeConst50 );
	nodeVar17 = textureSampleGrad( nodeUniform9, nodeUniform9_sampler, nodeConst54, nodeConst49, nodeConst50 );
	let nodeConst55 = ( ( ( nodeVar17.w * nodeConst51 ) * vImpostorTile.y ) * ( 1.0 - nodeConst52 ) );
	let nodeConst56 = floor( ( vImpostorTile.x + 0.5 ) );
	let nodeConst57 = min( ( floor( vImpostorTile.z ) + 1.0 ), 2.0 );
	let nodeConst58 = ( 0.5 - ( ( vImpostorTile.w - nodeUniform10.value[ i32( nodeConst57 ) ].x ) / ( nodeUniform11.value[ i32( nodeConst57 ) ].x * 2.0 ) ) );
	let nodeConst59 = ( vec2<f32>( 0.5, 0.5 ) / object.nodeUniform12 );
	let nodeConst60 = clamp( vec2<f32>( vImpostorUv.x, nodeConst58 ), nodeConst59, ( vec2<f32>( 1.0, 1.0 ) - nodeConst59 ) );
	let nodeConst61 = ( ( vec2<f32>( nodeConst56, nodeConst57 ) + nodeConst60 ) / vec2<f32>( 8.0, 3.0 ) );
	let nodeConst62 = ( vec2<f32>( 1.0, ( -0.5 / nodeUniform11.value[ i32( nodeConst57 ) ].x ) ) / vec2<f32>( 8.0, 3.0 ) );
	let nodeConst63 = ( vec2<f32>( dpdx( vImpostorUv.x ), dpdx( vImpostorTile.w ) ) * nodeConst62 );
	let nodeConst64 = ( vec2<f32>( - dpdy( vImpostorUv.x ), - dpdy( vImpostorTile.w ) ) * nodeConst62 );
	nodeVar18 = textureSampleGrad( nodeUniform24, nodeUniform24_sampler, nodeConst61, nodeConst63, nodeConst64 );
	nodeVar19 = textureSampleGrad( nodeUniform9, nodeUniform9_sampler, nodeConst61, nodeConst63, nodeConst64 );
	let nodeConst65 = ( step( 0.0, nodeConst58 ) * step( nodeConst58, 1.0 ) );
	let nodeConst66 = ( ( ( nodeVar19.w * nodeConst65 ) * ( 1.0 - vImpostorTile.y ) ) * nodeConst52 );
	let nodeConst67 = ( ( vec2<f32>( tsl_mod_float( ( nodeConst56 + 1.0 ), 8.0 ), nodeConst57 ) + nodeConst60 ) / vec2<f32>( 8.0, 3.0 ) );
	nodeVar20 = textureSampleGrad( nodeUniform24, nodeUniform24_sampler, nodeConst67, nodeConst63, nodeConst64 );
	nodeVar21 = textureSampleGrad( nodeUniform9, nodeUniform9_sampler, nodeConst67, nodeConst63, nodeConst64 );
	let nodeConst68 = ( ( ( nodeVar21.w * nodeConst65 ) * vImpostorTile.y ) * nodeConst52 );
	normalView = normalize( ( render.cameraViewMatrix * vec4<f32>( ( object.nodeUniform23 * normalize( ( ( ( ( ( ( ( nodeVar14 * vec4<f32>( nodeConst53 ) ) + ( nodeVar16 * vec4<f32>( nodeConst55 ) ) ) + ( nodeVar18 * vec4<f32>( nodeConst66 ) ) ) + ( nodeVar20 * vec4<f32>( nodeConst68 ) ) ) / vec4<f32>( max( ( ( ( nodeConst53 + nodeConst55 ) + nodeConst66 ) + nodeConst68 ), 0.0001 ) ) ).xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ) ) ), 0.0 ) ).xyz );
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst69 = vec2<f32>( Roughness, clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) );
	nodeVar22 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst69, 0.0 ).xy;
	let dfg = nodeVar22;
	let multiScatteringCompensation = ( ( SpecularColorBlended * vec3<f32>( ( ( 1.0 / ( dfg.x + dfg.y ) ) - 1.0 ) ) ) + vec3<f32>( 1.0 ) );
	totalScatteringDielectric = fn126( SpecularColor, SpecularF90, dfg );
	irradiance = vec3<f32>( 0.0, 0.0, 0.0 );
	normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
	let nodeConst70 = normalize( render.nodeUniform28 );
	irradiance = ( irradiance + mix( render.nodeUniform26, render.nodeUniform27, ( ( dot( normalWorld, nodeConst70 ) * 0.5 ) + 0.5 ) ) );
	radiance = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst71 = dot( normalize( ( render.cameraWorldMatrix * vec4<f32>( normalize( mix( reflect( ( - positionViewDirection ), normalView ), normalView, ( ( ( Roughness * Roughness ) * Roughness ) * Roughness ) ) ), 0.0 ) ).xyz ), nodeConst70 );
	let nodeConst72 = ( length( vec2<f32>( dpdx( nodeConst71 ), - dpdy( nodeConst71 ) ) ) * 0.5 );
	let nodeConst73 = ( nodeConst71 + nodeConst72 );
	let nodeConst74 = ( Roughness * Roughness );
	let nodeConst75 = ( ( nodeConst74 * 2.0 ) / ( nodeConst74 + 1.0 ) );
	let nodeConst76 = ( ( nodeConst75 * nodeConst75 ) * ( 1.0 - ( nodeConst71 * nodeConst71 ) ) );
	let nodeConst77 = ( nodeConst71 - nodeConst72 );
	radiance = ( radiance + ( mix( render.nodeUniform26, render.nodeUniform27, clamp( ( ( nodeConst71 / max( ( sqrt( ( ( nodeConst73 * nodeConst73 ) + nodeConst76 ) ) + sqrt( ( ( nodeConst77 * nodeConst77 ) + nodeConst76 ) ) ), 0.0002 ) ) + 0.5 ), 0.0, 1.0 ) ) / vec3<f32>( 3.141592653589793 ) ) );
	let nodeConst78 = normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform30 - render.nodeUniform31 ), 0.0 ) ).xyz );
	shadowPositionWorld = v_positionWorld;
	let nodeConst79 = ( render.nodeUniform33 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform34 ) ) ), 1.0 ) );
	let nodeConst80 = ( nodeConst79.xyz / vec3<f32>( nodeConst79.w ) );
	let nodeConst81 = vec3<f32>( nodeConst80.x, ( 1.0 - nodeConst80.y ), ( nodeConst80.z + render.nodeUniform35 ) );

	if ( ( ( ( ( ( nodeConst81.x >= 0.0 ) && ( nodeConst81.x <= 1.0 ) ) && ( nodeConst81.y >= 0.0 ) ) && ( nodeConst81.y <= 1.0 ) ) && ( nodeConst81.z <= 1.0 ) ) ) {

		let nodeConst82 = ( fn33( fragCoord.xy ) * 6.28318530718 );
		let nodeConst83 = ( vec2<f32>( render.nodeUniform37 ) * ( vec2<f32>( 1.0, 1.0 ) / render.nodeUniform38 ) );
		let nodeConst84 = ( nodeConst81.xy + ( fn35( 0, 5, nodeConst82 ) * nodeConst83 ) );
		nodeVar24 = textureSampleCompare( nodeUniform36, nodeUniform36_sampler, nodeConst84, nodeConst81.z );
		let nodeConst85 = ( nodeConst81.xy + ( fn35( 1, 5, nodeConst82 ) * nodeConst83 ) );
		nodeVar25 = textureSampleCompare( nodeUniform36, nodeUniform36_sampler, nodeConst85, nodeConst81.z );
		let nodeConst86 = ( nodeConst81.xy + ( fn35( 2, 5, nodeConst82 ) * nodeConst83 ) );
		nodeVar26 = textureSampleCompare( nodeUniform36, nodeUniform36_sampler, nodeConst86, nodeConst81.z );
		let nodeConst87 = ( nodeConst81.xy + ( fn35( 3, 5, nodeConst82 ) * nodeConst83 ) );
		nodeVar27 = textureSampleCompare( nodeUniform36, nodeUniform36_sampler, nodeConst87, nodeConst81.z );
		let nodeConst88 = ( nodeConst81.xy + ( fn35( 4, 5, nodeConst82 ) * nodeConst83 ) );
		nodeVar28 = textureSampleCompare( nodeUniform36, nodeUniform36_sampler, nodeConst88, nodeConst81.z );
		nodeVar23 = ( ( ( ( ( nodeVar24 + nodeVar25 ) + nodeVar26 ) + nodeVar27 ) + nodeVar28 ) * 0.2 );

	} else {

		nodeVar23 = 1.0;

	}

	nodeVar29 = mix( 1.0, nodeVar23, render.nodeUniform39 );
	nodeVar30 = ( vec3<f32>( clamp( dot( normalView, nodeConst78 ), 0.0, 1.0 ) ) * ( render.nodeUniform32 * vec3<f32>( nodeVar29 ) ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst89 = clamp( dot( positionViewDirection, normalize( ( nodeConst78 + positionViewDirection ) ) ), 0.0, 1.0 );
	let nodeConst90 = exp2( ( ( ( nodeConst89 * -5.55473 ) - 6.98316 ) * nodeConst89 ) );
	directDiffuse = ( directDiffuse + ( ( nodeVar30 * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - ( ( SpecularColor * vec3<f32>( ( 1.0 - nodeConst90 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst90 ) ) ) ) ) );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst91 = normalize( ( nodeConst78 + positionViewDirection ) );
	let nodeConst92 = clamp( dot( positionViewDirection, nodeConst91 ), 0.0, 1.0 );
	let nodeConst93 = exp2( ( ( ( nodeConst92 * -5.55473 ) - 6.98316 ) * nodeConst92 ) );
	let nodeConst94 = max( Roughness, 0.045 );
	let nodeConst95 = ( nodeConst94 * nodeConst94 );
	directSpecular = ( directSpecular + ( ( nodeVar30 * ( ( ( ( SpecularColorBlended * vec3<f32>( ( 1.0 - nodeConst93 ) ) ) + vec3<f32>( ( SpecularF90 * nodeConst93 ) ) ) * vec3<f32>( fn120( nodeConst95, clamp( dot( normalView, nodeConst78 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( fn122( nodeConst95, clamp( dot( normalView, nodeConst91 ), 0.0, 1.0 ) ) ) ) ) * multiScatteringCompensation ) );
	ambientOcclusion = 1.0;
	nodeVar31 = ( ( ( irradiance * max( ( ( ( ( ( vec3<f32>( ambientOcclusion ) * ( ( DiffuseContribution * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( DiffuseContribution * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( ambientOcclusion ) ) + ( ( DiffuseContribution * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( ambientOcclusion ) ), vec3<f32>( ambientOcclusion ) ) ) * ( DiffuseContribution * vec3<f32>( 0.3183098861837907 ) ) ) * ( vec3<f32>( 1.0 ) - totalScatteringDielectric ) );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = ( indirectDiffuse + nodeVar31 );
	nodeVar32 = ( radiance * mix( totalScatteringDielectric, fn126( DiffuseColor.xyz, SpecularF90, dfg ), Metalness ) );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = ( indirectSpecular + nodeVar32 );
	let nodeConst96 = clamp( ( ambientOcclusion - ( 1.0 - pow( ( clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) + ambientOcclusion ), exp2( ( - ( 1.0 - ( Roughness * -16.0 ) ) ) ) ) ) ), 0.0, 1.0 );
	indirectSpecular = ( indirectSpecular * max( ( ( ( ( ( vec3<f32>( nodeConst96 ) * ( ( SpecularColorBlended * vec3<f32>( 2.0404 ) ) - vec3<f32>( 0.3324 ) ) ) + ( ( SpecularColorBlended * vec3<f32>( -4.7951 ) ) + vec3<f32>( 0.6417 ) ) ) * vec3<f32>( nodeConst96 ) ) + ( ( SpecularColorBlended * vec3<f32>( 2.7552 ) ) + vec3<f32>( 0.6903 ) ) ) * vec3<f32>( nodeConst96 ) ), vec3<f32>( nodeConst96 ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	Output = max( vec4<f32>( ( outgoingLight + EmissiveColor ), DiffuseColor.w ), vec4<f32>( 0.0 ) );
	nodeVar33 = vec4<f32>( mix( Output.xyz, render.nodeUniform40, smoothstep( render.nodeUniform41, render.nodeUniform42, ( - v_positionView.z ) ) ), Output.w );
	let nodeConst97 = nodeVar33;
	Output = nodeConst97;

	// result

	output.color = nodeConst97;

	return output;

}
