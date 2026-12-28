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
@binding( 1 ) @group( 1 ) var nodeUniform8 : texture_depth_multisampled_2d;
@binding( 2 ) @group( 1 ) var nodeUniform13_sampler : sampler;
@binding( 3 ) @group( 1 ) var nodeUniform13 : texture_2d<f32>;
@binding( 4 ) @group( 1 ) var nodeUniform16_sampler : sampler;
@binding( 5 ) @group( 1 ) var nodeUniform16 : texture_2d<f32>;
@binding( 6 ) @group( 1 ) var nodeUniform22_sampler : sampler_comparison;
@binding( 7 ) @group( 1 ) var nodeUniform22 : texture_depth_2d;
@binding( 8 ) @group( 1 ) var nodeUniform31_sampler : sampler;
@binding( 9 ) @group( 1 ) var nodeUniform31 : texture_3d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform11 : mat4x4<f32>,
	nodeUniform12 : i32,
	nodeUniform18 : mat3x3<f32>,
	nodeUniform33 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform9 : vec2<f32>,
	cameraNear : f32,
	cameraFar : f32,
	nodeUniform32 : f32,
	nodeUniform14 : u32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform24 : f32,
	nodeUniform25 : f32,
	nodeUniform29 : f32,
	nodeUniform30 : f32,
	nodeUniform15 : vec3<f32>,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform17 : mat4x4<f32>,
	nodeUniform20 : f32,
	nodeUniform21 : f32,
	nodeUniform23 : f32,
	cameraPosition : vec3<f32>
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
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec3<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec3<f32>;
var<private> nodeVar24 : vec3<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec3<f32>;
var<private> nodeVar27 : vec3<f32>;
var<private> nodeVar28 : vec3<f32>;
var<private> nodeVar29 : vec3<f32>;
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


fn tsl_mod_vec3( x : vec3f, y : vec3f ) -> vec3f { return x - y * floor( x / y ); }


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) positionLocal : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) v_normalViewGeometry : vec3<f32>,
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
	nodeVar6 = textureDimensions( nodeUniform8 );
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
	nodeVar13 = textureLoad( nodeUniform13, ( vec2<i32>( ( fragCoord.xy + vec2<f32>( f32( render.nodeUniform14 ) ) ) ) % vec2<i32>( 16 ) ), u32( 0u ) );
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
		let nodeConst3 = ( render.nodeUniform17 * vec4<f32>( ( shadowPositionWorld + ( normalWorld * vec3<f32>( render.nodeUniform20 ) ) ), 1.0 ) );
		let nodeConst4 = ( nodeConst3.xyz / vec3<f32>( nodeConst3.w ) );
		let nodeConst5 = vec3<f32>( nodeConst4.x, ( 1.0 - nodeConst4.y ), ( nodeConst4.z + render.nodeUniform21 ) );
		nodeVar15 = textureSample( nodeUniform16, nodeUniform16_sampler, nodeConst5.xy );

		if ( ( ( ( ( ( nodeConst5.x >= 0.0 ) && ( nodeConst5.x <= 1.0 ) ) && ( nodeConst5.y >= 0.0 ) ) && ( nodeConst5.y <= 1.0 ) ) && ( nodeConst5.z <= 1.0 ) ) ) {

			nodeVar17 = textureSampleCompare( nodeUniform22, nodeUniform22_sampler, nodeConst5.xy, nodeConst5.z );
			nodeVar16 = nodeVar17;

		} else {

			nodeVar16 = 1.0;

		}

		nodeVar18 = mix( vec4<f32>( 1.0 ), mix( nodeVar15, vec4<f32>( 1.0 ), vec4<f32>( nodeVar16 ) ), ( render.nodeUniform23 * nodeVar15.w ) );
		let nodeConst6 = ( render.nodeUniform26 - ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz );
		nodeVar19 = ( ( ( vec4<f32>( render.nodeUniform15, 1.0 ) * nodeVar18 ) * vec4<f32>( smoothstep( render.nodeUniform24, render.nodeUniform25, dot( normalize( nodeConst6 ), normalize( ( render.cameraViewMatrix * vec4<f32>( ( render.nodeUniform27 - render.nodeUniform28 ), 0.0 ) ).xyz ) ) ) ) ) * vec4<f32>( fn54( length( nodeConst6 ), render.nodeUniform29, render.nodeUniform30 ) ) ).xyz;
		nodeVar19 = ( vec4<f32>( nodeVar19, 1.0 ) * nodeVar18 ).xyz;
		nodeVar14 = ( nodeVar14 + nodeVar19 );
		let nodeConst7 = vec3<f32>( ( render.nodeUniform32 * 0.01 ), 0.0, ( render.nodeUniform32 * 0.03 ) );
		nodeVar20 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst7 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( 1.0 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar21 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst7 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( 0.5 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar22 = textureSampleLevel( nodeUniform31, nodeUniform31_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst7 * vec3<f32>( 2.0 ) ) ) * vec3<f32>( 0.2 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar23 = ( vec3<f32>( mix( 1.0, ( ( ( nodeVar20 + 0.5 ) * ( nodeVar21 + 0.5 ) ) * ( nodeVar22 + 0.5 ) ), object.nodeUniform33 ) ) * vec3<f32>( 0.01 ) );
		nodeVar24 = ( nodeVar14 * nodeVar23 );

		if ( ( nodeVar11 < nodeConst1 ) ) {

			nodeVar25 = nodeVar9;

		} else {

			nodeVar25 = 0.0;

		}

		nodeVar26 = ( nodeVar23 * vec3<f32>( nodeVar25 ) );
		nodeVar27 = exp( ( - nodeVar26 ) );

		nodeVar28 = select( vec3<f32>( 1.0 ), ( ( vec3<f32>( 1.0 ) - nodeVar27 ) / nodeVar26 ), ( nodeVar26 > vec3<f32>( 0.001 ) ) );

		nodeVar24 = ( nodeVar24 * ( nodeVar28 * vec3<f32>( nodeVar25 ) ) );
		nodeVar29 = ( nodeVar29 + ( nodeVar24 * nodeVar12 ) );
		nodeVar12 = ( nodeVar12 * nodeVar27 );

		if ( ( max( max( nodeVar12.x, nodeVar12.y ), nodeVar12.z ) < 0.0001 ) ) {

			break;
			

		}

		nodeVar11 = ( nodeVar11 + nodeVar9 );

	}

	nodeVar29 = ( nodeVar29 * vec3<f32>( DiffuseColor.w ) );
	DiffuseColor.w = ( DiffuseColor.w * ( 1.0 - dot( nodeVar12, vec3<f32>( 0.3333333333333333, 0.3333333333333333, 0.3333333333333333 ) ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	outgoingLight = nodeVar29;

	// result

	output.color = max( vec4<f32>( outgoingLight, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
