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
@binding( 4 ) @group( 1 ) var nodeUniform27_sampler : sampler;
@binding( 5 ) @group( 1 ) var nodeUniform27 : texture_3d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform11 : mat4x4<f32>,
	nodeUniform12 : i32,
	nodeUniform29 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform9 : vec2<f32>,
	cameraNear : f32,
	cameraFar : f32,
	nodeUniform28 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform14 : vec3<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform17 : vec3<f32>,
	nodeUniform19 : vec3<f32>,
	nodeUniform22 : vec3<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform23 : vec3<f32>,
	nodeUniform26 : vec3<f32>,
	nodeUniform25 : vec3<f32>,
	nodeUniform16 : vec3<f32>,
	nodeUniform20 : vec3<f32>,
	nodeUniform24 : vec3<f32>,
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
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : vec3<f32>;
var<private> nodeVar19 : vec3<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : vec3<f32>;
var<private> nodeVar22 : vec3<f32>;
var<private> nodeVar23 : vec3<f32>;
var<private> nodeVar24 : vec3<f32>;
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

fn fn130 ( v1 : vec3<f32>, v2 : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;

	let nodeConst0 = dot( v1, v2 );
	nodeVar0 = abs( nodeConst0 );
	nodeVar1 = ( ( ( ( nodeVar0 * 0.0145206 ) + 0.4965155 ) * nodeVar0 ) + 0.8543985 );
	nodeVar2 = ( ( ( nodeVar0 + 4.1616724 ) * nodeVar0 ) + 3.417594 );

	if ( ( nodeConst0 > 0.0 ) ) {

		let nodeConst1 = ( nodeVar1 / nodeVar2 );
		nodeVar3 = nodeConst1;

	} else {

		let nodeConst1 = ( nodeVar1 / nodeVar2 );
		nodeVar3 = ( ( inverseSqrt( max( ( 1.0 - ( nodeConst0 * nodeConst0 ) ), 1e-7 ) ) * 0.5 ) - nodeConst1 );

	}


	return ( cross( v1, v2 ) * vec3<f32>( nodeVar3 ) );

}


fn fn129 ( f : vec3<f32> ) -> f32 {

	

	let nodeConst0 = length( f );

	return max( ( ( ( nodeConst0 * nodeConst0 ) + f.z ) / ( nodeConst0 + 1.0 ) ), 0.0 );

}


fn fn132 ( P : vec3<f32>, p0 : vec3<f32>, p1 : vec3<f32>, p2 : vec3<f32>, p3 : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : vec3<f32>;
	var nodeVar2 : vec3<f32>;
	var nodeVar3 : vec3<f32>;
	var nodeVar4 : vec3<f32>;
	var nodeVar5 : vec3<f32>;
	var nodeVar6 : vec3<f32>;
	var nodeVar7 : vec3<f32>;

	nodeVar0 = ( p1 - p0 );
	nodeVar1 = ( p3 - p0 );
	nodeVar2 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( dot( cross( nodeVar0, nodeVar1 ), ( P - p0 ) ) >= 0.0 ) ) {

		nodeVar3 = normalize( ( p0 - P ) );
		nodeVar4 = normalize( ( p1 - P ) );
		nodeVar5 = normalize( ( p2 - P ) );
		nodeVar6 = normalize( ( p3 - P ) );
		nodeVar7 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar7 = ( nodeVar7 + fn130( nodeVar3, nodeVar4 ) );
		nodeVar7 = ( nodeVar7 + fn130( nodeVar4, nodeVar5 ) );
		nodeVar7 = ( nodeVar7 + fn130( nodeVar5, nodeVar6 ) );
		nodeVar7 = ( nodeVar7 + fn130( nodeVar6, nodeVar3 ) );
		nodeVar2 = vec3<f32>( fn129( abs( nodeVar7 ) ) );
		

	}


	return nodeVar2;

}


fn tsl_mod_vec3( x : vec3f, y : vec3f ) -> vec3f { return x - y * floor( x / y ); }


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) positionLocal : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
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
		nodeVar14 = ( nodeVar14 + pow( ( render.nodeUniform14 * fn132( ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz, ( ( render.nodeUniform16 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform17, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform18, 0.0 ) ).xyz ), ( ( render.nodeUniform16 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform17, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform18, 0.0 ) ).xyz ), ( ( render.nodeUniform16 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform17, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform18, 0.0 ) ).xyz ), ( ( render.nodeUniform16 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform17, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform18, 0.0 ) ).xyz ) ) ), vec3<f32>( 1.5 ) ) );
		nodeVar14 = ( nodeVar14 + pow( ( render.nodeUniform19 * fn132( ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz, ( ( render.nodeUniform20 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform21, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform22, 0.0 ) ).xyz ), ( ( render.nodeUniform20 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform21, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform22, 0.0 ) ).xyz ), ( ( render.nodeUniform20 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform21, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform22, 0.0 ) ).xyz ), ( ( render.nodeUniform20 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform21, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform22, 0.0 ) ).xyz ) ) ), vec3<f32>( 1.5 ) ) );
		nodeVar14 = ( nodeVar14 + pow( ( render.nodeUniform23 * fn132( ( render.cameraViewMatrix * vec4<f32>( nodeConst2, 1.0 ) ).xyz, ( ( render.nodeUniform24 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform25, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform26, 0.0 ) ).xyz ), ( ( render.nodeUniform24 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform25, 0.0 ) ).xyz ) - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform26, 0.0 ) ).xyz ), ( ( render.nodeUniform24 - ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform25, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform26, 0.0 ) ).xyz ), ( ( render.nodeUniform24 + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform25, 0.0 ) ).xyz ) + ( render.cameraViewMatrix * vec4<f32>( render.nodeUniform26, 0.0 ) ).xyz ) ) ), vec3<f32>( 1.5 ) ) );
		let nodeConst3 = vec3<f32>( render.nodeUniform28, 0.0, ( render.nodeUniform28 * 0.3 ) );
		nodeVar15 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst3 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( 0.1 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar16 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst3 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( 0.05 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar17 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, tsl_mod_vec3( ( ( nodeConst2 + ( nodeConst3 * vec3<f32>( 2.0 ) ) ) * vec3<f32>( 0.02 ) ), vec3<f32>( 1.0 ) ), 0.0 ).x;
		nodeVar18 = ( vec3<f32>( mix( 1.0, ( ( ( nodeVar15 + 0.5 ) * ( nodeVar16 + 0.5 ) ) * ( nodeVar17 + 0.5 ) ), object.nodeUniform29 ) ) * vec3<f32>( 0.01 ) );
		nodeVar19 = ( nodeVar14 * nodeVar18 );

		if ( ( nodeVar11 < nodeConst1 ) ) {

			nodeVar20 = nodeVar9;

		} else {

			nodeVar20 = 0.0;

		}

		nodeVar21 = ( nodeVar18 * vec3<f32>( nodeVar20 ) );
		nodeVar22 = exp( ( - nodeVar21 ) );

		nodeVar23 = select( vec3<f32>( 1.0 ), ( ( vec3<f32>( 1.0 ) - nodeVar22 ) / nodeVar21 ), ( nodeVar21 > vec3<f32>( 0.001 ) ) );

		nodeVar19 = ( nodeVar19 * ( nodeVar23 * vec3<f32>( nodeVar20 ) ) );
		nodeVar24 = ( nodeVar24 + ( nodeVar19 * nodeVar12 ) );
		nodeVar12 = ( nodeVar12 * nodeVar22 );

		if ( ( max( max( nodeVar12.x, nodeVar12.y ), nodeVar12.z ) < 0.0001 ) ) {

			break;
			

		}

		nodeVar11 = ( nodeVar11 + nodeVar9 );

	}

	nodeVar24 = ( nodeVar24 * vec3<f32>( DiffuseColor.w ) );
	DiffuseColor.w = ( DiffuseColor.w * ( 1.0 - dot( nodeVar12, vec3<f32>( 0.3333333333333333, 0.3333333333333333, 0.3333333333333333 ) ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	outgoingLight = nodeVar24;

	// result

	output.color = max( vec4<f32>( outgoingLight, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
