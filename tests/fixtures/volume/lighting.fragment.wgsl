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
@binding( 1 ) @group( 1 ) var nodeUniform8 : texture_depth_2d;
@binding( 2 ) @group( 1 ) var nodeUniform13_sampler : sampler;
@binding( 3 ) @group( 1 ) var nodeUniform13 : texture_2d<f32>;
@binding( 4 ) @group( 1 ) var nodeUniform22_sampler : sampler_comparison;
@binding( 5 ) @group( 1 ) var nodeUniform22 : texture_depth_cube;
@binding( 6 ) @group( 1 ) var nodeUniform32_sampler : sampler_comparison;
@binding( 7 ) @group( 1 ) var nodeUniform32 : texture_depth_2d;
@binding( 8 ) @group( 1 ) var nodeUniform41_sampler : sampler;
@binding( 9 ) @group( 1 ) var nodeUniform41 : texture_2d<f32>;
@binding( 10 ) @group( 1 ) var nodeUniform42_sampler : sampler;
@binding( 11 ) @group( 1 ) var nodeUniform42 : texture_3d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform11 : mat4x4<f32>,
	nodeUniform12 : i32,
	nodeUniform16 : mat3x3<f32>,
	nodeUniform27 : f32,
	nodeUniform44 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform9 : vec2<f32>,
	cameraNear : f32,
	cameraFar : f32,
	nodeUniform43 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform25 : f32,
	nodeUniform26 : f32,
	nodeUniform34 : f32,
	nodeUniform35 : f32,
	nodeUniform39 : f32,
	nodeUniform40 : f32,
	nodeUniform29 : vec3<f32>,
	nodeUniform37 : vec3<f32>,
	nodeUniform38 : vec3<f32>,
	nodeUniform28 : mat4x4<f32>,
	nodeUniform24 : vec3<f32>,
	nodeUniform36 : vec3<f32>,
	nodeUniform15 : mat4x4<f32>,
	nodeUniform18 : f32,
	nodeUniform23 : f32,
	nodeUniform30 : f32,
	nodeUniform31 : f32,
	nodeUniform33 : f32,
	cameraPosition : vec3<f32>,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform21 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec2<u32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : vec3<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : vec3<f32>;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : vec3<f32>;
var<private> nodeVar31 : vec3<f32>;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : vec3<f32>;
var<private> nodeVar34 : vec3<f32>;
var<private> nodeVar35 : vec3<f32>;
var<private> nodeVar36 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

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


fn fn140 ( cosTheta : f32, g : f32 ) -> f32 {

	

	let nodeConst0 = ( g * g );

	return ( ( 1.0 - nodeConst0 ) / pow( ( ( nodeConst0 + 1.0 ) - ( ( g * 2.0 ) * cosTheta ) ), 1.5 ) );

}


fn tsl_mod_vec3( x : vec3f, y : vec3f ) -> vec3f { return x - y * floor( x / y ); }


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) positionLocal : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) v_normalViewGeometry : vec3<f32>,
	@location( 4 ) v_positionViewDirection : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( vec3<f32>( 0.0, 0.0, 0.0 ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform0 );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar0 = ( object.nodeUniform1 * vec4<f32>( render.cameraPosition, 1.0 ) ).xyz;
	nodeVar1 = ( positionLocal - nodeVar0 );
	nodeVar2 = min( ( ( object.nodeUniform3 - nodeVar0 ) / nodeVar1 ), ( ( object.nodeUniform4 - nodeVar0 ) / nodeVar1 ) );
	nodeVar3 = clamp( max( max( nodeVar2.x, nodeVar2.y ), nodeVar2.z ), 0.0, 1.0 );
	nodeVar4 = mix( render.cameraPosition, v_positionWorld, nodeVar3 );
	nodeVar6 = textureDimensions( nodeUniform8, u32( 0 ) );
	nodeVar5 = textureLoad( nodeUniform8, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( ( fragCoord.xy / render.nodeUniform9 ) ) * vec2<f32>( nodeVar6 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar6 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	nodeVar7 = min( ( ( ( render.cameraNear * render.cameraFar ) / ( ( ( render.cameraFar - render.cameraNear ) * nodeVar5 ) - render.cameraFar ) ) / v_positionView.z ), 1.0 );

	if ( ( nodeVar7 <= nodeVar3 ) ) {

		discard;
		

	}

	nodeVar8 = mix( render.cameraPosition, v_positionWorld, nodeVar7 );
	nodeVar9 = ( length( ( object.nodeUniform11 * vec4<f32>( ( object.nodeUniform4 - object.nodeUniform3 ), 0.0 ) ).xyz ) / f32( object.nodeUniform12 ) );
	let nodeConst0 = ( nodeVar8 - nodeVar4 );
	nodeVar10 = normalize( nodeConst0 );
	nodeVar11 = 0.0;
	nodeVar12 = vec3<f32>( 1.0, 1.0, 1.0 );
	nodeVar13 = textureLoad( nodeUniform13, ( vec2<i32>( fragCoord.xy ) % vec2<i32>( 16 ) ), u32( 0u ) );
	nodeVar11 = ( nodeVar11 + ( nodeVar13.x * nodeVar9 ) );
	let nodeConst1 = length( nodeConst0 );

	for ( var i : i32 = 0; i < i32( min( ceil( ( nodeConst1 / nodeVar9 ) ), f32( object.nodeUniform12 ) ) ); i ++ ) {

		nodeVar14 = vec3<f32>( 0.0 );
		let nodeConst2 = ( nodeVar4 + ( nodeVar10 * vec3<f32>( nodeVar11 ) ) );
		shadowPositionWorld = nodeConst2;
		normalViewGeometry = normalize( v_normalViewGeometry );
		NORMAL_normalView = ( normalViewGeometry * vec3<f32>( -1.0 ) );
		normalView = NORMAL_normalView;
		normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
		let nodeConst3 = ( render.nodeUniform15 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform18 ) ) ), 1.0 ) ).xyz;
		let nodeConst4 = abs( nodeConst3 );
		nodeVar15 = 1.0;
		let nodeConst5 = max( max( nodeConst4.x, nodeConst4.y ), nodeConst4.z );

		if ( ( ( ( nodeConst5 - render.nodeUniform19 ) <= 0.0 ) && ( ( nodeConst5 - render.nodeUniform20 ) >= 0.0 ) ) ) {

			let nodeConst6 = ( render.nodeUniform19 - render.nodeUniform20 );
			let nodeConst7 = ( ( render.nodeUniform19 / nodeConst6 ) + render.nodeUniform21 );
			let nodeConst8 = length( nodeConst3 );
			let nodeConst9 = ( - ( ( render.nodeUniform20 * render.nodeUniform19 ) / ( nodeConst6 * nodeConst8 ) ) );
			let nodeConst10 = normalize( nodeConst3 );
			nodeVar16 = textureSampleCompare( nodeUniform22, nodeUniform22_sampler, vec3<f32>( ( - nodeConst10.x ), nodeConst10.yz ), ( nodeConst7 + ( nodeConst9 / ( nodeConst5 / nodeConst8 ) ) ) );
			nodeVar15 = nodeVar16;
			

		}

		nodeVar17 = mix( 1.0, nodeVar15, render.nodeUniform23 );
		let nodeConst11 = ( render.nodeUniform24 - ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz );
		nodeVar18 = ( ( render.nodeUniform14 * vec3<f32>( nodeVar17 ) ) * vec3<f32>( fn54( length( nodeConst11 ), render.nodeUniform25, render.nodeUniform26 ) ) );
		nodeVar18 = ( nodeVar18 * vec3<f32>( nodeVar17 ) );
		positionViewDirection = normalize( v_positionViewDirection );
		let nodeConst12 = ( - positionViewDirection );
		let nodeConst13 = clamp( object.nodeUniform27, -0.99, 0.99 );
		nodeVar18 = ( nodeVar18 * vec3<f32>( fn140( dot( normalize( nodeConst11 ), nodeConst12 ), nodeConst13 ) ) );
		nodeVar14 = ( nodeVar14 + nodeVar18 );
		let nodeConst14 = ( render.nodeUniform28 * vec4<f32>( nodeConst2, 1.0 ) );
		let nodeConst15 = ( nodeConst14.xyz / vec3<f32>( nodeConst14.w ) );

		if ( all( ( abs( ( ( nodeConst15 * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ) ) < vec3<f32>( 1.0 ) ) ) ) {

			shadowPositionWorld = nodeConst2;
			let nodeConst16 = ( render.nodeUniform28 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform30 ) ) ), 1.0 ) );
			let nodeConst17 = ( nodeConst16.xyz / vec3<f32>( nodeConst16.w ) );
			let nodeConst18 = vec3<f32>( nodeConst17.x, ( 1.0 - nodeConst17.y ), ( nodeConst17.z + render.nodeUniform31 ) );

			if ( ( ( ( ( ( nodeConst18.x >= 0.0 ) && ( nodeConst18.x <= 1.0 ) ) && ( nodeConst18.y >= 0.0 ) ) && ( nodeConst18.y <= 1.0 ) ) && ( nodeConst18.z <= 1.0 ) ) ) {

				nodeVar21 = textureSampleCompare( nodeUniform32, nodeUniform32_sampler, nodeConst18.xy, nodeConst18.z );
				nodeVar20 = nodeVar21;

			} else {

				nodeVar20 = 1.0;

			}

			nodeVar22 = mix( 1.0, nodeVar20, render.nodeUniform33 );
			let nodeConst19 = ( render.nodeUniform36 - ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz );
			let nodeConst20 = normalize( nodeConst19 );
			let nodeConst21 = ( ( ( render.nodeUniform29 * vec3<f32>( nodeVar22 ) ) * vec3<f32>( smoothstep( render.nodeUniform34, render.nodeUniform35, dot( nodeConst20, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform37 - render.nodeUniform38 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( fn54( length( nodeConst19 ), render.nodeUniform39, render.nodeUniform40 ) ) );
			nodeVar23 = textureSample( nodeUniform41, nodeUniform41_sampler, nodeConst15.xy );
			nodeVar19 = ( vec4<f32>( nodeConst21, 1.0 ) * nodeVar23 );

		} else {

			shadowPositionWorld = nodeConst2;
			let nodeConst16 = ( render.nodeUniform28 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform30 ) ) ), 1.0 ) );
			let nodeConst17 = ( nodeConst16.xyz / vec3<f32>( nodeConst16.w ) );
			let nodeConst18 = vec3<f32>( nodeConst17.x, ( 1.0 - nodeConst17.y ), ( nodeConst17.z + render.nodeUniform31 ) );

			if ( ( ( ( ( ( nodeConst18.x >= 0.0 ) && ( nodeConst18.x <= 1.0 ) ) && ( nodeConst18.y >= 0.0 ) ) && ( nodeConst18.y <= 1.0 ) ) && ( nodeConst18.z <= 1.0 ) ) ) {

				nodeVar21 = textureSampleCompare( nodeUniform32, nodeUniform32_sampler, nodeConst18.xy, nodeConst18.z );
				nodeVar24 = nodeVar21;

			} else {

				nodeVar24 = 1.0;

			}

			nodeVar22 = mix( 1.0, nodeVar24, render.nodeUniform33 );
			let nodeConst19 = ( render.nodeUniform36 - ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz );
			let nodeConst20 = normalize( nodeConst19 );
			let nodeConst21 = ( ( ( render.nodeUniform29 * vec3<f32>( nodeVar22 ) ) * vec3<f32>( smoothstep( render.nodeUniform34, render.nodeUniform35, dot( nodeConst20, normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform37 - render.nodeUniform38 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( fn54( length( nodeConst19 ), render.nodeUniform39, render.nodeUniform40 ) ) );
			nodeVar19 = vec4<f32>( nodeConst21, 1.0 );

		}

		nodeVar25 = nodeVar19.xyz;
		shadowPositionWorld = nodeConst2;
		let nodeConst16 = ( render.nodeUniform28 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform30 ) ) ), 1.0 ) );
		let nodeConst17 = ( nodeConst16.xyz / vec3<f32>( nodeConst16.w ) );
		let nodeConst18 = vec3<f32>( nodeConst17.x, ( 1.0 - nodeConst17.y ), ( nodeConst17.z + render.nodeUniform31 ) );

		if ( ( ( ( ( ( nodeConst18.x >= 0.0 ) && ( nodeConst18.x <= 1.0 ) ) && ( nodeConst18.y >= 0.0 ) ) && ( nodeConst18.y <= 1.0 ) ) && ( nodeConst18.z <= 1.0 ) ) ) {

			nodeVar21 = textureSampleCompare( nodeUniform32, nodeUniform32_sampler, nodeConst18.xy, nodeConst18.z );
			nodeVar26 = nodeVar21;

		} else {

			nodeVar26 = 1.0;

		}

		nodeVar22 = mix( 1.0, nodeVar26, render.nodeUniform33 );
		nodeVar25 = ( nodeVar25 * vec3<f32>( nodeVar22 ) );
		let nodeConst19 = ( render.nodeUniform36 - ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz );
		let nodeConst20 = normalize( nodeConst19 );
		nodeVar25 = ( nodeVar25 * vec3<f32>( fn140( dot( nodeConst20, nodeConst12 ), nodeConst13 ) ) );
		nodeVar14 = ( nodeVar14 + nodeVar25 );
		let nodeConst22 = vec3<f32>( render.nodeUniform43, 0.0, ( render.nodeUniform43 * 0.3 ) );
		nodeVar27 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst22 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( 0.1 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar28 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst22 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( 0.05 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar29 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst22 * vec3<f32>( 2.0 ) ) ) * vec3<f32>( 0.02 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar30 = ( vec3<f32>( mix( 1.0, ( ( ( nodeVar27 + 0.5 ) * ( nodeVar28 + 0.5 ) ) * ( nodeVar29 + 0.5 ) ), object.nodeUniform44 ) ) * vec3<f32>( 0.01 ) );
		nodeVar31 = ( nodeVar14 * nodeVar30 );

		if ( ( nodeVar11 < nodeConst1 ) ) {

			nodeVar32 = nodeVar9;

		} else {

			nodeVar32 = 0.0;

		}

		nodeVar33 = ( nodeVar30 * vec3<f32>( nodeVar32 ) );
		nodeVar34 = exp( ( - nodeVar33 ) );

		nodeVar35 = select( vec3<f32>( 1.0 ), ( ( vec3<f32>( 1.0 ) - nodeVar34 ) / nodeVar33 ), ( nodeVar33 > vec3<f32>( 0.001 ) ) );

		nodeVar31 = ( nodeVar31 * ( nodeVar35 * vec3<f32>( nodeVar32 ) ) );
		nodeVar36 = ( nodeVar36 + ( nodeVar31 * nodeVar12 ) );
		nodeVar12 = ( nodeVar12 * nodeVar34 );

		if ( ( max( max( nodeVar12.x, nodeVar12.y ), nodeVar12.z ) < 0.0001 ) ) {

			break;
			

		}

		nodeVar11 = ( nodeVar11 + nodeVar9 );

	}

	nodeVar36 = ( nodeVar36 * vec3<f32>( DiffuseColor.w ) );
	DiffuseColor.w = ( DiffuseColor.w * ( 1.0 - dot( nodeVar12, vec3<f32>( 0.3333333333333333, 0.3333333333333333, 0.3333333333333333 ) ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	outgoingLight = nodeVar36;

	// result

	output.color = max( vec4<f32>( outgoingLight, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
