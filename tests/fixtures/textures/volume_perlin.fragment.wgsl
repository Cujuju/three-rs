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
@binding( 1 ) @group( 1 ) var nodeUniform3_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform3 : texture_3d<f32>;

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform2 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : u32,
	nodeUniform6 : f32,
	nodeUniform9 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : bool;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : bool;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec3<f32>;
var<private> nodeVar15 : vec3<f32>;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec3<f32>;

// codes
fn fn142 ( orig : vec3<f32>, dir : vec3<f32> ) -> vec2<f32> {

	

	let nodeConst0 = ( vec3<f32>( 1.0 ) / dir );
	let nodeConst1 = ( ( vec3<f32>( -0.5, -0.5, -0.5 ) - orig ) * nodeConst0 );
	let nodeConst2 = ( ( vec3<f32>( 0.5, 0.5, 0.5 ) - orig ) * nodeConst0 );
	let nodeConst3 = min( nodeConst1, nodeConst2 );
	let nodeConst4 = max( nodeConst1, nodeConst2 );

	return vec2<f32>( max( nodeConst3.x, max( nodeConst3.y, nodeConst3.z ) ), min( nodeConst4.x, min( nodeConst4.y, nodeConst4.z ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec3<f32>,
	@location( 1 ) nodeVarying1 : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar1 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar2 = false;
	let nodeConst0 = normalize( nodeVarying1 );
	nodeVar3 = fn142( nodeVarying0, nodeConst0 );

	if ( ( nodeVar3.x > nodeVar3.y ) ) {

		discard;
		

	}

	nodeVar3 = vec2<f32>( max( nodeVar3.x, 0.0 ), nodeVar3.y );
	nodeVar4 = ( vec3<f32>( 1.0 ) / abs( nodeConst0 ) );
	nodeVar5 = min( nodeVar4.x, min( nodeVar4.y, nodeVar4.z ) );
	nodeVar5 = ( nodeVar5 / object.nodeUniform2 );
	nodeVar6 = ( nodeVarying0 + ( vec3<f32>( nodeVar3.x ) * nodeConst0 ) );

	for ( var i : f32 = nodeVar3.x; i < nodeVar3.y; i += nodeVar5 ) {

		nodeVar7 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeVar6 + vec3<f32>( 0.5 ) ), 0.0 ).x;
		nodeVar8 = nodeVar7;

		if ( ( nodeVar8 > object.nodeUniform4 ) ) {

			nodeVar9 = nodeVar6;
			nodeVar10 = bool( object.nodeUniform5 );

			if ( ( nodeVar10 && nodeVar2 ) ) {

				nodeVar11 = nodeVar1;
				nodeVar12 = nodeVar6;

				for ( var i : i32 = 0; i < 4; i ++ ) {

					let nodeConst1 = ( ( nodeVar11 + nodeVar12 ) * vec3<f32>( 0.5 ) );
					nodeVar13 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeConst1 + vec3<f32>( 0.5 ) ), 0.0 ).x;
					let nodeConst2 = nodeVar13;
					let nodeConst3 = ( nodeConst2 > object.nodeUniform4 );
					nodeVar12 = select( nodeVar12, nodeConst1, nodeConst3 );
					nodeVar11 = select( nodeConst1, nodeVar11, nodeConst3 );

				}

				nodeVar9 = nodeVar12;
				

			}

			nodeVar16 = vec3<f32>( 0.0, 0.0, 0.0 );
			let nodeConst4 = ( nodeVar9 + vec3<f32>( 0.5 ) );

			if ( ( nodeConst4.x < 0.0001 ) ) {

				nodeVar16 = vec3<f32>( 1.0, 0.0, 0.0 );
				

			} else {


				if ( ( nodeConst4.y < 0.0001 ) ) {

					nodeVar16 = vec3<f32>( 0.0, 1.0, 0.0 );
					

				} else {


					if ( ( nodeConst4.z < 0.0001 ) ) {

						nodeVar16 = vec3<f32>( 0.0, 0.0, 1.0 );
						

					} else {


						if ( ( nodeConst4.x > 0.9999 ) ) {

							nodeVar16 = vec3<f32>( -1.0, 0.0, 0.0 );
							

						} else {


							if ( ( nodeConst4.y > 0.9999 ) ) {

								nodeVar16 = vec3<f32>( 0.0, -1.0, 0.0 );
								

							} else {


								if ( ( nodeConst4.z > 0.9999 ) ) {

									nodeVar16 = vec3<f32>( 0.0, 0.0, -1.0 );
									

								} else {

									nodeVar17 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeConst4 + vec3<f32>( -0.01, 0.0, 0.0 ) ), 0.0 ).x;
									nodeVar18 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeConst4 + vec3<f32>( 0.01, 0.0, 0.0 ) ), 0.0 ).x;
									nodeVar19 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeConst4 + vec3<f32>( 0.0, -0.01, 0.0 ) ), 0.0 ).x;
									nodeVar20 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeConst4 + vec3<f32>( 0.0, 0.01, 0.0 ) ), 0.0 ).x;
									nodeVar21 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeConst4 + vec3<f32>( 0.0, 0.0, -0.01 ) ), 0.0 ).x;
									nodeVar22 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, ( nodeConst4 + vec3<f32>( 0.0, 0.0, 0.01 ) ), 0.0 ).x;
									nodeVar16 = vec3<f32>( ( nodeVar17 - nodeVar18 ), ( nodeVar19 - nodeVar20 ), ( nodeVar21 - nodeVar22 ) );
									

								}

								

							}

							

						}

						

					}

					

				}

				

			}

			nodeVar23 = ( ( normalize( nodeVar16 ) * vec3<f32>( 0.5 ) ) + ( ( nodeVar9 * vec3<f32>( 1.5 ) ) + vec3<f32>( 0.25 ) ) );
			nodeVar0.x = nodeVar23[ 0 ];
			nodeVar0.y = nodeVar23[ 1 ];
			nodeVar0.z = nodeVar23[ 2 ];
			nodeVar0.w = 1.0;
			break;
			

		}

		nodeVar1 = nodeVar6;
		nodeVar2 = true;
		nodeVar6 = ( nodeVar6 + ( nodeConst0 * vec3<f32>( nodeVar5 ) ) );

	}

	DiffuseColor = nodeVar0;
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform6 );

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
