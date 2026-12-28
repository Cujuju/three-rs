// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : vec2<f32>,
	
};
var<private> output : OutputType;

// uniforms
@binding( 1 ) @group( 1 ) var nodeUniform8 : texture_depth_2d;
@binding( 2 ) @group( 1 ) var nodeUniform23_sampler : sampler_comparison;
@binding( 3 ) @group( 1 ) var nodeUniform23 : texture_depth_cube;
@binding( 4 ) @group( 1 ) var nodeUniform32_sampler : sampler_comparison;
@binding( 5 ) @group( 1 ) var nodeUniform32 : texture_depth_2d;
@binding( 6 ) @group( 1 ) var nodeUniform41_sampler : sampler;
@binding( 7 ) @group( 1 ) var nodeUniform41 : texture_2d<f32>;
@binding( 8 ) @group( 1 ) var nodeUniform42_sampler : sampler;
@binding( 9 ) @group( 1 ) var nodeUniform42 : texture_3d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform11 : mat4x4<f32>,
	nodeUniform12 : i32,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform17 : mat3x3<f32>,
	nodeUniform43 : f32,
	nodeUniform44 : f32,
	nodeUniform48 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform9 : vec2<f32>,
	cameraNear : f32,
	cameraFar : f32,
	nodeUniform45 : mat4x4<f32>,
	nodeUniform46 : mat4x4<f32>,
	nodeUniform47 : mat4x4<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform15 : vec3<f32>,
	nodeUniform26 : f32,
	nodeUniform27 : f32,
	nodeUniform34 : f32,
	nodeUniform35 : f32,
	nodeUniform39 : f32,
	nodeUniform40 : f32,
	nodeUniform29 : vec3<f32>,
	nodeUniform37 : vec3<f32>,
	nodeUniform38 : vec3<f32>,
	nodeUniform28 : mat4x4<f32>,
	nodeUniform25 : vec3<f32>,
	nodeUniform36 : vec3<f32>,
	nodeUniform16 : mat4x4<f32>,
	nodeUniform19 : f32,
	nodeUniform24 : f32,
	nodeUniform30 : f32,
	nodeUniform31 : f32,
	nodeUniform33 : f32,
	cameraPosition : vec3<f32>,
	nodeUniform20 : f32,
	nodeUniform21 : f32,
	nodeUniform22 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Output : vec4<f32>;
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
var<private> nodeVar13 : vec3<f32>;
var<private> shadowPositionWorld : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> normalWorld : vec3<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : vec3<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : vec3<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : vec3<f32>;
var<private> nodeVar30 : vec3<f32>;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : vec3<f32>;
var<private> nodeVar33 : vec3<f32>;
var<private> nodeVar34 : vec3<f32>;
var<private> nodeVar35 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;
var<private> modelViewMatrix : mat4x4<f32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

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


fn tsl_mod_vec3( x : vec3f, y : vec3f ) -> vec3f { return x - y * floor( x / y ); }


@fragment
fn main( @location( 0 ) positionLocal : vec3<f32>,
	@location( 1 ) positionPrevious : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@location( 3 ) v_positionView : vec3<f32>,
	@location( 4 ) v_normalViewGeometry : vec3<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	DiffuseColor = vec4<f32>( vec3<f32>( 0.0, 0.0, 0.0 ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform0 );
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
	nodeVar11 = ( nodeVar11 + ( fract( ( fn33( ( fragCoord.xy + ( vec2<f32>( object.nodeUniform13, object.nodeUniform14 ) * vec2<f32>( 100.0 ) ) ) ) + object.nodeUniform13 ) ) * nodeVar9 ) );
	let nodeConst1 = length( nodeConst0 );

	for ( var i : i32 = 0; i < i32( min( ceil( ( nodeConst1 / nodeVar9 ) ), f32( object.nodeUniform12 ) ) ); i ++ ) {

		nodeVar13 = vec3<f32>( 0.0 );
		let nodeConst2 = ( nodeVar4 + ( nodeVar10 * vec3<f32>( nodeVar11 ) ) );
		shadowPositionWorld = nodeConst2;
		normalViewGeometry = normalize( v_normalViewGeometry );
		NORMAL_normalView = ( normalViewGeometry * vec3<f32>( -1.0 ) );
		normalView = NORMAL_normalView;
		normalWorld = normalize( ( vec4<f32>( normalView, 0.0 ) * render.cameraViewMatrix ).xyz );
		let nodeConst3 = ( render.nodeUniform16 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform19 ) ) ), 1.0 ) ).xyz;
		let nodeConst4 = abs( nodeConst3 );
		nodeVar14 = 1.0;
		let nodeConst5 = max( max( nodeConst4.x, nodeConst4.y ), nodeConst4.z );

		if ( ( ( ( nodeConst5 - render.nodeUniform20 ) <= 0.0 ) && ( ( nodeConst5 - render.nodeUniform21 ) >= 0.0 ) ) ) {

			let nodeConst6 = ( render.nodeUniform20 - render.nodeUniform21 );
			let nodeConst7 = ( ( render.nodeUniform20 / nodeConst6 ) + render.nodeUniform22 );
			let nodeConst8 = length( nodeConst3 );
			let nodeConst9 = ( - ( ( render.nodeUniform21 * render.nodeUniform20 ) / ( nodeConst6 * nodeConst8 ) ) );
			let nodeConst10 = normalize( nodeConst3 );
			nodeVar15 = textureSampleCompare( nodeUniform23, nodeUniform23_sampler, vec3<f32>( ( - nodeConst10.x ), nodeConst10.yz ), ( nodeConst7 + ( nodeConst9 / ( nodeConst5 / nodeConst8 ) ) ) );
			nodeVar14 = nodeVar15;
			

		}

		nodeVar16 = mix( 1.0, nodeVar14, render.nodeUniform24 );
		nodeVar17 = ( ( render.nodeUniform15 * vec3<f32>( nodeVar16 ) ) * vec3<f32>( fn54( length( ( render.nodeUniform25 - ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz ) ), render.nodeUniform26, render.nodeUniform27 ) ) );
		nodeVar17 = ( nodeVar17 * vec3<f32>( nodeVar16 ) );
		nodeVar13 = ( nodeVar13 + nodeVar17 );
		let nodeConst11 = ( render.nodeUniform28 * vec4<f32>( nodeConst2, 1.0 ) );
		let nodeConst12 = ( nodeConst11.xyz / vec3<f32>( nodeConst11.w ) );

		if ( all( ( abs( ( ( nodeConst12 * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ) ) < vec3<f32>( 1.0 ) ) ) ) {

			shadowPositionWorld = nodeConst2;
			let nodeConst13 = ( render.nodeUniform28 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform30 ) ) ), 1.0 ) );
			let nodeConst14 = ( nodeConst13.xyz / vec3<f32>( nodeConst13.w ) );
			let nodeConst15 = vec3<f32>( nodeConst14.x, ( 1.0 - nodeConst14.y ), ( nodeConst14.z + render.nodeUniform31 ) );

			if ( ( ( ( ( ( nodeConst15.x >= 0.0 ) && ( nodeConst15.x <= 1.0 ) ) && ( nodeConst15.y >= 0.0 ) ) && ( nodeConst15.y <= 1.0 ) ) && ( nodeConst15.z <= 1.0 ) ) ) {

				nodeVar20 = textureSampleCompare( nodeUniform32, nodeUniform32_sampler, nodeConst15.xy, nodeConst15.z );
				nodeVar19 = nodeVar20;

			} else {

				nodeVar19 = 1.0;

			}

			nodeVar21 = mix( 1.0, nodeVar19, render.nodeUniform33 );
			let nodeConst16 = ( render.nodeUniform36 - ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz );
			let nodeConst17 = ( ( ( render.nodeUniform29 * vec3<f32>( nodeVar21 ) ) * vec3<f32>( smoothstep( render.nodeUniform34, render.nodeUniform35, dot( normalize( nodeConst16 ), normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform37 - render.nodeUniform38 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( fn54( length( nodeConst16 ), render.nodeUniform39, render.nodeUniform40 ) ) );
			nodeVar22 = textureSample( nodeUniform41, nodeUniform41_sampler, nodeConst12.xy );
			nodeVar18 = ( vec4<f32>( nodeConst17, 1.0 ) * nodeVar22 );

		} else {

			shadowPositionWorld = nodeConst2;
			let nodeConst13 = ( render.nodeUniform28 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform30 ) ) ), 1.0 ) );
			let nodeConst14 = ( nodeConst13.xyz / vec3<f32>( nodeConst13.w ) );
			let nodeConst15 = vec3<f32>( nodeConst14.x, ( 1.0 - nodeConst14.y ), ( nodeConst14.z + render.nodeUniform31 ) );

			if ( ( ( ( ( ( nodeConst15.x >= 0.0 ) && ( nodeConst15.x <= 1.0 ) ) && ( nodeConst15.y >= 0.0 ) ) && ( nodeConst15.y <= 1.0 ) ) && ( nodeConst15.z <= 1.0 ) ) ) {

				nodeVar20 = textureSampleCompare( nodeUniform32, nodeUniform32_sampler, nodeConst15.xy, nodeConst15.z );
				nodeVar23 = nodeVar20;

			} else {

				nodeVar23 = 1.0;

			}

			nodeVar21 = mix( 1.0, nodeVar23, render.nodeUniform33 );
			let nodeConst16 = ( render.nodeUniform36 - ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz );
			let nodeConst17 = ( ( ( render.nodeUniform29 * vec3<f32>( nodeVar21 ) ) * vec3<f32>( smoothstep( render.nodeUniform34, render.nodeUniform35, dot( normalize( nodeConst16 ), normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform37 - render.nodeUniform38 ), 0.0 ) ).xyz ) ) ) ) ) * vec3<f32>( fn54( length( nodeConst16 ), render.nodeUniform39, render.nodeUniform40 ) ) );
			nodeVar18 = vec4<f32>( nodeConst17, 1.0 );

		}

		nodeVar24 = nodeVar18.xyz;
		shadowPositionWorld = nodeConst2;
		let nodeConst13 = ( render.nodeUniform28 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform30 ) ) ), 1.0 ) );
		let nodeConst14 = ( nodeConst13.xyz / vec3<f32>( nodeConst13.w ) );
		let nodeConst15 = vec3<f32>( nodeConst14.x, ( 1.0 - nodeConst14.y ), ( nodeConst14.z + render.nodeUniform31 ) );

		if ( ( ( ( ( ( nodeConst15.x >= 0.0 ) && ( nodeConst15.x <= 1.0 ) ) && ( nodeConst15.y >= 0.0 ) ) && ( nodeConst15.y <= 1.0 ) ) && ( nodeConst15.z <= 1.0 ) ) ) {

			nodeVar20 = textureSampleCompare( nodeUniform32, nodeUniform32_sampler, nodeConst15.xy, nodeConst15.z );
			nodeVar25 = nodeVar20;

		} else {

			nodeVar25 = 1.0;

		}

		nodeVar21 = mix( 1.0, nodeVar25, render.nodeUniform33 );
		nodeVar24 = ( nodeVar24 * vec3<f32>( nodeVar21 ) );
		nodeVar13 = ( nodeVar13 + nodeVar24 );
		let nodeConst18 = vec3<f32>( object.nodeUniform43, 0.0, ( object.nodeUniform43 * 0.3 ) );
		nodeVar26 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst18 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( 0.1 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar27 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst18 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( 0.05 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar28 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst18 * vec3<f32>( 2.0 ) ) ) * vec3<f32>( 0.02 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar29 = ( vec3<f32>( mix( 1.0, ( ( ( nodeVar26 + 0.5 ) * ( nodeVar27 + 0.5 ) ) * ( nodeVar28 + 0.5 ) ), object.nodeUniform44 ) ) * vec3<f32>( 0.01 ) );
		nodeVar30 = ( nodeVar13 * nodeVar29 );

		if ( ( nodeVar11 < nodeConst1 ) ) {

			nodeVar31 = nodeVar9;

		} else {

			nodeVar31 = 0.0;

		}

		nodeVar32 = ( nodeVar29 * vec3<f32>( nodeVar31 ) );
		nodeVar33 = exp( ( - nodeVar32 ) );

		nodeVar34 = select( vec3<f32>( 1.0 ), ( ( vec3<f32>( 1.0 ) - nodeVar33 ) / nodeVar32 ), ( nodeVar32 > vec3<f32>( 0.001 ) ) );

		nodeVar30 = ( nodeVar30 * ( nodeVar34 * vec3<f32>( nodeVar31 ) ) );
		nodeVar35 = ( nodeVar35 + ( nodeVar30 * nodeVar12 ) );
		nodeVar12 = ( nodeVar12 * nodeVar33 );

		if ( ( max( max( nodeVar12.x, nodeVar12.y ), nodeVar12.z ) < 0.0001 ) ) {

			break;
			

		}

		nodeVar11 = ( nodeVar11 + nodeVar9 );

	}

	nodeVar35 = ( nodeVar35 * vec3<f32>( DiffuseColor.w ) );
	DiffuseColor.w = ( DiffuseColor.w * ( 1.0 - dot( nodeVar12, vec3<f32>( 0.3333333333333333, 0.3333333333333333, 0.3333333333333333 ) ) ) );
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	outgoingLight = nodeVar35;
	Output = max( vec4<f32>( outgoingLight, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	output.m0 = Output;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform11 );
	let nodeConst19 = ( ( render.nodeUniform45 * modelViewMatrix ) * vec4<f32>( positionLocal, 1.0 ) );
	let nodeConst20 = ( ( render.nodeUniform46 * ( render.nodeUniform47 * object.nodeUniform48 ) ) * vec4<f32>( positionPrevious, 1.0 ) );
	let nodeConst21 = ( ( nodeConst19.xy / vec2<f32>( nodeConst19.w ) ) - ( nodeConst20.xy / vec2<f32>( nodeConst20.w ) ) );
	output.m1 = nodeConst21;

	// result

	return output;

}
