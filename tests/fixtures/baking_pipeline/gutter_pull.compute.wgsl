// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_storage_2d<rgba16float, write>;
@binding( 1 ) @group( 0 ) var nodeUniform1 : texture_storage_2d<rgba16float, read>;
@binding( 2 ) @group( 0 ) var nodeUniform2 : texture_storage_2d<rgba16float, read>;

// vars
var<private> nodeVar0 : vec2<u32>;
var<private> nodeVar1 : vec2<i32>;
var<private> nodeVar2 : vec2<i32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec2<f32>;
var<private> nodeVar16 : vec2<i32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;

// codes


@compute @workgroup_size( 8, 8, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32>,
	@builtin( subgroup_size ) subgroupSize : u32 ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 8 * numWorkgroups.x )
		+ globalId.z * ( 8 * numWorkgroups.x ) * ( 8 * numWorkgroups.y );

	// flow
	// code


	// flow -> Gutter Fill / Pull
	nodeVar0 = globalId.xy;

	if ( ( ( nodeVar0.x < textureDimensions( nodeUniform0 ).x ) && ( nodeVar0.y < textureDimensions( nodeUniform0 ).y ) ) ) {

		nodeVar1 = vec2<i32>( ( ( nodeVar0 * textureDimensions( nodeUniform1 ) ) / textureDimensions( nodeUniform0 ) ) );
		nodeVar2 = vec2<i32>( ( ( ( nodeVar0 + vec2<u32>( u32( 1.0 ) ) ) * textureDimensions( nodeUniform1 ) ) / textureDimensions( nodeUniform0 ) ) );
		nodeVar3 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar4 = textureLoad( nodeUniform1, nodeVar1 );
		nodeVar3 = ( nodeVar3 + nodeVar4 );
		nodeVar5 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 1, 0 ) ) );
		nodeVar3 = ( nodeVar3 + nodeVar5 );
		nodeVar6 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 0, 1 ) ) );
		nodeVar3 = ( nodeVar3 + nodeVar6 );
		nodeVar7 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 1, 1 ) ) );
		nodeVar3 = ( nodeVar3 + nodeVar7 );

		if ( ( ( textureDimensions( nodeUniform1 ).x != ( textureDimensions( nodeUniform0 ).x * 2u ) ) || ( textureDimensions( nodeUniform1 ).y != ( textureDimensions( nodeUniform0 ).y * 2u ) ) ) ) {


			if ( ( ( ( nodeVar1.x + 2 ) < nodeVar2.x ) && ( ( nodeVar1.y + 0 ) < nodeVar2.y ) ) ) {

				nodeVar8 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 2, 0 ) ) );
				nodeVar3 = ( nodeVar3 + nodeVar8 );
				

			}


			if ( ( ( ( nodeVar1.x + 2 ) < nodeVar2.x ) && ( ( nodeVar1.y + 1 ) < nodeVar2.y ) ) ) {

				nodeVar9 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 2, 1 ) ) );
				nodeVar3 = ( nodeVar3 + nodeVar9 );
				

			}


			if ( ( ( ( nodeVar1.x + 0 ) < nodeVar2.x ) && ( ( nodeVar1.y + 2 ) < nodeVar2.y ) ) ) {

				nodeVar10 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 0, 2 ) ) );
				nodeVar3 = ( nodeVar3 + nodeVar10 );
				

			}


			if ( ( ( ( nodeVar1.x + 1 ) < nodeVar2.x ) && ( ( nodeVar1.y + 2 ) < nodeVar2.y ) ) ) {

				nodeVar11 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 1, 2 ) ) );
				nodeVar3 = ( nodeVar3 + nodeVar11 );
				

			}


			if ( ( ( ( nodeVar1.x + 2 ) < nodeVar2.x ) && ( ( nodeVar1.y + 2 ) < nodeVar2.y ) ) ) {

				nodeVar12 = textureLoad( nodeUniform1, ( nodeVar1 + vec2<i32>( 2, 2 ) ) );
				nodeVar3 = ( nodeVar3 + nodeVar12 );
				

			}

			

		}


		if ( ( nodeVar3.w > 0.0 ) ) {

			nodeVar13 = 1.0;

		} else {

			nodeVar13 = 0.0;

		}

		nodeVar14 = vec4<f32>( ( ( nodeVar3.xyz / vec3<f32>( max( nodeVar3.w, 1e-8 ) ) ) * vec3<f32>( nodeVar13 ) ), nodeVar13 );

		if ( ( nodeVar14.w == 0.0 ) ) {

			nodeVar15 = ( ( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 0.5 ) ) * ( vec2<f32>( textureDimensions( nodeUniform2 ) ) / vec2<f32>( textureDimensions( nodeUniform0 ) ) ) ) - vec2<f32>( 0.5 ) );
			nodeVar16 = vec2<i32>( floor( nodeVar15 ) );
			nodeVar17 = fract( nodeVar15 );
			nodeVar18 = textureLoad( nodeUniform2, clamp( ( nodeVar16 + vec2<i32>( 0, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2 ) ) - vec2<i32>( i32( 1.0 ) ) ) ) );
			nodeVar19 = textureLoad( nodeUniform2, clamp( ( nodeVar16 + vec2<i32>( 1, 0 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2 ) ) - vec2<i32>( i32( 1.0 ) ) ) ) );
			nodeVar20 = textureLoad( nodeUniform2, clamp( ( nodeVar16 + vec2<i32>( 0, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2 ) ) - vec2<i32>( i32( 1.0 ) ) ) ) );
			nodeVar21 = textureLoad( nodeUniform2, clamp( ( nodeVar16 + vec2<i32>( 1, 1 ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( textureDimensions( nodeUniform2 ) ) - vec2<i32>( i32( 1.0 ) ) ) ) );
			nodeVar14 = vec4<f32>( mix( mix( nodeVar18.xyz, nodeVar19.xyz, nodeVar17.x ), mix( nodeVar20.xyz, nodeVar21.xyz, nodeVar17.x ), nodeVar17.y ), 0.0 );
			

		}

		textureStore( nodeUniform0, nodeVar0, nodeVar14 );
		

	}


	

}
