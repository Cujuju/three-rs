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
@binding( 1 ) @group( 1 ) var nodeUniform8_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform8 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : i32,
	nodeUniform10 : f32,
	nodeUniform11 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform9 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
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
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec3<f32>;
var<private> nodeVar20 : vec3<f32>;
var<private> nodeVar21 : vec3<f32>;
var<private> nodeVar22 : vec3<f32>;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes
fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}




@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) positionLocal : vec3<f32>,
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
	nodeVar5 = ( length( ( object.nodeUniform6 * vec4<f32>( ( object.nodeUniform4 - object.nodeUniform3 ), 0.0 ) ).xyz ) / f32( object.nodeUniform7 ) );
	let nodeConst0 = ( v_positionWorld - nodeVar4 );
	nodeVar6 = normalize( nodeConst0 );
	nodeVar7 = 0.0;
	nodeVar8 = vec3<f32>( 1.0, 1.0, 1.0 );
	nodeVar7 = ( nodeVar7 + ( fn33( fragCoord.xy ) * nodeVar5 ) );
	let nodeConst1 = length( nodeConst0 );

	for ( var i : i32 = 0; i < i32( min( ceil( ( nodeConst1 / nodeVar5 ) ), f32( object.nodeUniform7 ) ) ); i ++ ) {

		nodeVar9 = vec3<f32>( 0.0 );
		nodeVar10 = ( vec3<f32>( 0.0 ) * vec3<f32>( 0.01 ) );
		nodeVar11 = ( nodeVar9 * nodeVar10 );
		let nodeConst2 = ( nodeVar4 + ( nodeVar6 * vec3<f32>( nodeVar7 ) ) );
		let nodeConst3 = ( ( render.nodeUniform9 * object.nodeUniform10 ) * 0.004 );
		nodeVar12 = textureSampleLevel( nodeUniform8, nodeUniform8_sampler, ( ( nodeConst2.xz * vec2<f32>( 0.0011 ) ) + vec2<f32>( nodeConst3 ) ), 0.0 );
		nodeVar13 = textureSampleLevel( nodeUniform8, nodeUniform8_sampler, ( ( nodeConst2.xz * vec2<f32>( 0.005 ) ) - vec2<f32>( ( nodeConst3 * 2.0 ) ) ), 0.0 );
		nodeVar14 = ( ( nodeConst2.x / 110.0 ) + ( ( ( nodeVar12.xyz.x - 0.5 ) * 2.2 ) + ( ( nodeVar13.xyz.y - 0.5 ) * 0.35 ) ) );
		nodeVar15 = ( ( nodeConst2.y - 55.0 ) / 70.0 );
		let nodeConst4 = floor( nodeVar14 );
		nodeVar16 = textureSampleLevel( nodeUniform8, nodeUniform8_sampler, vec2<f32>( ( ( nodeConst2.z * 0.0017 ) + nodeConst3 ), ( nodeConst4 * 0.37 ) ), 0.0 );
		nodeVar17 = textureSampleLevel( nodeUniform8, nodeUniform8_sampler, vec2<f32>( ( ( nodeConst2.z * 0.012 ) - ( nodeConst3 * 3.0 ) ), ( ( nodeConst4 * 0.13 ) + nodeConst3 ) ), 0.0 );
		nodeVar11 = ( nodeVar11 + ( ( ( ( ( ( ( mix( mix( vec3<f32>( 1.0, 0.04970656597728775, 0.2746773120495699 ), vec3<f32>( 0.024157632443547246, 1.0, 0.24620132669705552 ), smoothstep( 0.0, 0.12, nodeVar15 ) ), vec3<f32>( 0.14412847084818123, 0.04518620437910499, 1.0 ), smoothstep( 0.2, 0.8, nodeVar15 ) ) * vec3<f32>( exp( ( abs( ( fract( nodeVar14 ) - 0.5 ) ) * -26.0 ) ) ) ) * vec3<f32>( smoothstep( 0.35, 0.7, nodeVar16.xyz.z ) ) ) * vec3<f32>( ( ( smoothstep( 0.0, 0.08, nodeVar15 ) * exp( ( ( nodeVar15 * -4.0 ) / ( ( nodeVar17.xyz.x * 1.4 ) + 0.3 ) ) ) ) * smoothstep( 1.0, 0.7, nodeVar15 ) ) ) ) * vec3<f32>( ( ( nodeVar17.xyz.x * 1.5 ) + 0.2 ) ) ) * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( 16.0 ) ) * vec3<f32>( 0.01 ) ) );

		if ( ( nodeVar7 < nodeConst1 ) ) {

			nodeVar18 = nodeVar5;

		} else {

			nodeVar18 = 0.0;

		}

		nodeVar19 = ( nodeVar10 * vec3<f32>( nodeVar18 ) );
		nodeVar20 = exp( ( - nodeVar19 ) );

		nodeVar21 = select( vec3<f32>( 1.0 ), ( ( vec3<f32>( 1.0 ) - nodeVar20 ) / nodeVar19 ), ( nodeVar19 > vec3<f32>( 0.001 ) ) );

		nodeVar11 = ( nodeVar11 * ( nodeVar21 * vec3<f32>( nodeVar18 ) ) );
		nodeVar22 = ( nodeVar22 + ( nodeVar11 * nodeVar8 ) );
		nodeVar8 = ( nodeVar8 * nodeVar20 );

		if ( ( max( max( nodeVar8.x, nodeVar8.y ), nodeVar8.z ) < 0.0001 ) ) {

			break;
			

		}

		nodeVar7 = ( nodeVar7 + nodeVar5 );

	}

	nodeVar22 = ( nodeVar22 * vec3<f32>( DiffuseColor.w ) );
	DiffuseColor.w = ( DiffuseColor.w * ( 1.0 - dot( nodeVar8, vec3<f32>( 0.3333333333333333, 0.3333333333333333, 0.3333333333333333 ) ) ) );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );
	outgoingLight = nodeVar22;

	// result

	output.color = max( vec4<f32>( outgoingLight, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
