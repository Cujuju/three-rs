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
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;
@binding( 2 ) @group( 0 ) var nodeUniform1 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform2 : texture_2d<f32>;

struct objectStruct {
	nodeUniform3 : u32,
	nodeUniform4 : vec2<f32>,
	nodeUniform5 : f32,
	nodeUniform6 : i32,
	nodeUniform7 : f32,
	nodeUniform8 : f32
};
@binding( 4 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : bool;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec2<i32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : vec3<f32>;
var<private> nodeVar18 : vec3<f32>;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : vec2<i32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec2<i32>( fragCoord.xy );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst0, u32( 0u ) );
	nodeVar1 = nodeVar0;
	nodeVar2 = textureLoad( nodeUniform1, nodeConst0, u32( 0u ) );
	nodeVar3 = nodeVar2;
	nodeVar4 = nodeVar1;

	if ( ( ( nodeVar3.w > 0.0 ) && ( nodeVar1.w >= 0.0 ) ) ) {

		nodeVar5 = textureLoad( nodeUniform2, nodeConst0, u32( 0u ) );
		nodeVar6 = vec4<f32>( nodeVar5.xyz, 1.0 );
		nodeVar7 = dot( nodeVar1.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
		nodeVar8 = nodeVar1.w;
		nodeVar9 = bool( object.nodeUniform3 );

		if ( nodeVar9 ) {

			nodeVar10 = vec2<f32>( 0.0, 0.0 );

			for ( var y : i32 = -1; y <= 1; y ++ ) {

				for ( var x : i32 = -1; x <= 1; x ++ ) {

					let nodeConst1 = vec2<i32>( object.nodeUniform4 );
					nodeVar11 = clamp( ( nodeConst0 + vec2<i32>( x, y ) ), vec2<i32>( 0, 0 ), ( nodeConst1 - vec2<i32>( i32( 1.0 ) ) ) );
					nodeVar12 = textureLoad( nodeUniform0, nodeVar11, u32( 0u ) );
					nodeVar13 = nodeVar12.w;
					nodeVar14 = textureLoad( nodeUniform1, nodeVar11, u32( 0u ) );

					if ( ( ( nodeVar13 >= 0.0 ) && ( nodeVar14.w == nodeVar3.w ) ) ) {

						let nodeConst2 = ( ( 2.0 - abs( f32( x ) ) ) * ( 2.0 - abs( f32( y ) ) ) );
						nodeVar10 = ( nodeVar10 + vec2<f32>( ( ( nodeVar13 * nodeVar13 ) * nodeConst2 ), nodeConst2 ) );
						

					}


				}

			}

			nodeVar8 = sqrt( ( nodeVar10.x / max( nodeVar10.y, 0.000001 ) ) );
			

		}

		nodeVar15 = ( 1.0 / ( ( object.nodeUniform5 * nodeVar8 ) + 0.000001 ) );
		nodeVar16 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar17 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar18 = vec3<f32>( 0.0, 0.0, 0.0 );

		for ( var y : i32 = -1; y <= 1; y ++ ) {

			for ( var x : i32 = -1; x <= 1; x ++ ) {

				nodeVar19 = f32( x );
				nodeVar20 = f32( y );
				nodeVar21 = ( 1.0 * 1.0 );
				nodeVar22 = ( nodeConst0 + ( vec2<i32>( x, y ) * vec2<i32>( object.nodeUniform6 ) ) );
				let nodeConst1 = vec2<i32>( object.nodeUniform4 );

				if ( ( ( ( ( nodeVar22.x >= 0 ) && ( nodeVar22.y >= 0 ) ) && ( nodeVar22.x < nodeConst1.x ) ) && ( nodeVar22.y < nodeConst1.y ) ) ) {

					nodeVar23 = textureLoad( nodeUniform1, nodeVar22, u32( 0u ) );
					nodeVar24 = nodeVar23;
					nodeVar25 = textureLoad( nodeUniform0, nodeVar22, u32( 0u ) );
					nodeVar26 = nodeVar25;

					if ( ( ( nodeVar24.w == nodeVar3.w ) && ( nodeVar26.w >= 0.0 ) ) ) {

						nodeVar27 = textureLoad( nodeUniform2, nodeVar22, u32( 0u ) );
						nodeVar28 = vec4<f32>( nodeVar27.xyz, 1.0 );
						nodeVar29 = ( abs( ( dot( nodeVar26.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - nodeVar7 ) ) * nodeVar15 );
						let nodeConst3 = ( nodeVar24.xyz - nodeVar3.xyz );
						nodeVar30 = ( ( pow( max( dot( nodeVar6.xyz, nodeVar28.xyz ), 0.0 ), object.nodeUniform7 ) * exp( ( - ( ( ( abs( dot( nodeVar6.xyz, nodeConst3 ) ) / ( length( nodeConst3 ) + 1e-9 ) ) / object.nodeUniform8 ) + nodeVar29 ) ) ) ) * nodeVar21 );
						nodeVar31 = ( ( nodeVar30 * nodeVar30 ) * ( nodeVar26.w * nodeVar26.w ) );
						nodeVar16 = ( nodeVar16 + vec3<f32>( nodeVar30, ( nodeVar30 * nodeVar19 ), ( nodeVar30 * nodeVar20 ) ) );
						nodeVar17 = ( nodeVar17 + ( nodeVar26.xyz * vec3<f32>( nodeVar30 ) ) );
						nodeVar18 = ( nodeVar18 + vec3<f32>( nodeVar31, ( nodeVar31 * nodeVar19 ), ( nodeVar31 * nodeVar20 ) ) );
						

					}

					

				}


			}

		}


		if ( ( nodeVar16.x > 0.0 ) ) {

			nodeVar4 = vec4<f32>( ( nodeVar17 / vec3<f32>( nodeVar16.x ) ), ( sqrt( nodeVar18.x ) / nodeVar16.x ) );
			

		}

		

	}


	// result

	output.color = nodeVar4;

	return output;

}
