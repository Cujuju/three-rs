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
var<private> nodeVar19 : vec3<f32>;
var<private> nodeVar20 : vec3<f32>;
var<private> nodeVar21 : vec3<f32>;
var<private> nodeVar22 : vec3<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec2<i32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : vec3<f32>;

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
		nodeVar19 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar20 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar21 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar22 = vec3<f32>( 0.0, 0.0, 0.0 );

		for ( var y : i32 = -1; y <= 1; y ++ ) {

			for ( var x : i32 = -1; x <= 1; x ++ ) {

				nodeVar23 = f32( x );
				nodeVar24 = f32( y );
				nodeVar25 = ( ( ( 2.0 - abs( nodeVar23 ) ) / 4.0 ) * ( ( 2.0 - abs( nodeVar24 ) ) / 4.0 ) );
				nodeVar26 = ( nodeConst0 + ( vec2<i32>( x, y ) * vec2<i32>( object.nodeUniform6 ) ) );
				let nodeConst1 = vec2<i32>( object.nodeUniform4 );

				if ( ( ( ( ( nodeVar26.x >= 0 ) && ( nodeVar26.y >= 0 ) ) && ( nodeVar26.x < nodeConst1.x ) ) && ( nodeVar26.y < nodeConst1.y ) ) ) {

					nodeVar27 = textureLoad( nodeUniform1, nodeVar26, u32( 0u ) );
					nodeVar28 = nodeVar27;
					nodeVar29 = textureLoad( nodeUniform0, nodeVar26, u32( 0u ) );
					nodeVar30 = nodeVar29;

					if ( ( ( nodeVar28.w == nodeVar3.w ) && ( nodeVar30.w >= 0.0 ) ) ) {

						nodeVar31 = textureLoad( nodeUniform2, nodeVar26, u32( 0u ) );
						nodeVar32 = vec4<f32>( nodeVar31.xyz, 1.0 );
						nodeVar33 = ( abs( ( dot( nodeVar30.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - nodeVar7 ) ) * nodeVar15 );
						let nodeConst3 = ( nodeVar28.xyz - nodeVar3.xyz );
						nodeVar34 = ( ( pow( max( dot( nodeVar6.xyz, nodeVar32.xyz ), 0.0 ), object.nodeUniform7 ) * exp( ( - ( ( ( abs( dot( nodeVar6.xyz, nodeConst3 ) ) / ( length( nodeConst3 ) + 1e-9 ) ) / object.nodeUniform8 ) + nodeVar33 ) ) ) ) * nodeVar25 );
						nodeVar35 = ( ( nodeVar34 * nodeVar34 ) * ( nodeVar30.w * nodeVar30.w ) );
						nodeVar16 = ( nodeVar16 + vec3<f32>( nodeVar34, ( nodeVar34 * nodeVar23 ), ( nodeVar34 * nodeVar24 ) ) );
						nodeVar18 = ( nodeVar18 + ( nodeVar30.xyz * vec3<f32>( nodeVar34 ) ) );
						nodeVar21 = ( nodeVar21 + vec3<f32>( nodeVar35, ( nodeVar35 * nodeVar23 ), ( nodeVar35 * nodeVar24 ) ) );
						nodeVar17 = ( nodeVar17 + vec3<f32>( ( nodeVar34 * ( nodeVar23 * nodeVar23 ) ), ( nodeVar34 * ( nodeVar23 * nodeVar24 ) ), ( nodeVar34 * ( nodeVar24 * nodeVar24 ) ) ) );
						nodeVar19 = ( nodeVar19 + ( nodeVar30.xyz * vec3<f32>( ( nodeVar34 * nodeVar23 ) ) ) );
						nodeVar20 = ( nodeVar20 + ( nodeVar30.xyz * vec3<f32>( ( nodeVar34 * nodeVar24 ) ) ) );
						nodeVar22 = ( nodeVar22 + vec3<f32>( ( nodeVar35 * ( nodeVar23 * nodeVar23 ) ), ( nodeVar35 * ( nodeVar23 * nodeVar24 ) ), ( nodeVar35 * ( nodeVar24 * nodeVar24 ) ) ) );
						

					}

					

				}


			}

		}


		if ( ( nodeVar16.x > 0.0 ) ) {

			let nodeConst4 = ( nodeVar16.x * 0.1 );
			let nodeConst5 = ( nodeVar17.x + nodeConst4 );
			let nodeConst6 = ( nodeVar17.z + nodeConst4 );
			nodeVar36 = vec3<f32>( ( ( nodeConst5 * nodeConst6 ) - ( nodeVar17.y * nodeVar17.y ) ), ( ( nodeVar16.z * nodeVar17.y ) - ( nodeVar16.y * nodeConst6 ) ), ( ( nodeVar16.y * nodeVar17.y ) - ( nodeVar16.z * nodeConst5 ) ) );
			nodeVar36 = ( nodeVar36 / vec3<f32>( ( ( ( nodeVar16.x * nodeVar36.x ) + ( nodeVar16.y * nodeVar36.y ) ) + ( nodeVar16.z * nodeVar36.z ) ) ) );
			nodeVar4 = vec4<f32>( max( ( ( ( nodeVar18 * vec3<f32>( nodeVar36.x ) ) + ( nodeVar19 * vec3<f32>( nodeVar36.y ) ) ) + ( nodeVar20 * vec3<f32>( nodeVar36.z ) ) ), vec3<f32>( 0.0 ) ), sqrt( max( ( ( ( ( ( ( ( nodeVar36.x * nodeVar36.x ) * nodeVar21.x ) + ( ( nodeVar36.y * nodeVar36.y ) * nodeVar22.x ) ) + ( ( nodeVar36.z * nodeVar36.z ) * nodeVar22.z ) ) + ( ( ( nodeVar36.x * nodeVar36.y ) * nodeVar21.y ) * 2.0 ) ) + ( ( ( nodeVar36.x * nodeVar36.z ) * nodeVar21.z ) * 2.0 ) ) + ( ( ( nodeVar36.y * nodeVar36.z ) * nodeVar22.y ) * 2.0 ) ), 0.0 ) ) );
			

		}

		

	}


	// result

	output.color = nodeVar4;

	return output;

}
