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
@binding( 3 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform4_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform4 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : vec2<f32>,
	nodeUniform5 : u32,
	nodeUniform6 : f32,
	nodeUniform7 : i32,
	nodeUniform8 : f32,
	nodeUniform9 : f32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : vec2<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : bool;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : vec2<i32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : vec3<f32>;
var<private> nodeVar25 : vec3<f32>;
var<private> nodeVar26 : vec3<f32>;
var<private> nodeVar27 : vec3<f32>;
var<private> nodeVar28 : vec3<f32>;
var<private> nodeVar29 : vec3<f32>;
var<private> nodeVar30 : vec3<f32>;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : vec2<i32>;
var<private> nodeVar35 : vec2<f32>;
var<private> nodeVar36 : vec2<f32>;
var<private> nodeVar37 : vec4<f32>;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : vec2<f32>;
var<private> nodeVar41 : vec3<f32>;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : vec3<f32>;
var<private> nodeVar49 : vec2<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec2<i32>( fragCoord.xy );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst0, u32( 0u ) );
	nodeVar1 = nodeVar0;
	let nodeConst1 = ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5, 0.5 ) ) / object.nodeUniform2 );
	let nodeConst2 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst1.x, ( 1.0 - nodeConst1.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
	let nodeConst3 = ( nodeConst2.xyz / vec3<f32>( nodeConst2.w ) );
	nodeVar2 = ( nodeConst3 / vec3<f32>( nodeConst3.z ) );
	let nodeConst4 = ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 1.5, 0.5 ) ) / object.nodeUniform2 );
	let nodeConst5 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst4.x, ( 1.0 - nodeConst4.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
	let nodeConst6 = ( nodeConst5.xyz / vec3<f32>( nodeConst5.w ) );
	nodeVar3 = ( ( nodeConst6 / vec3<f32>( nodeConst6.z ) ) - nodeVar2 );
	let nodeConst7 = ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5, 1.5 ) ) / object.nodeUniform2 );
	let nodeConst8 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst7.x, ( 1.0 - nodeConst7.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), 0.5 ), 1.0 ) );
	let nodeConst9 = ( nodeConst8.xyz / vec3<f32>( nodeConst8.w ) );
	nodeVar4 = ( ( nodeConst9 / vec3<f32>( nodeConst9.z ) ) - nodeVar2 );
	nodeVar5 = textureLoad( nodeUniform3, nodeConst0, u32( 0u ) ).xy;
	nodeVar6 = nodeVar5;
	nodeVar7 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeConst0.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeConst0.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar6.x ) ), floor( ( nodeVar6.y / 256.0 ) ) );
	nodeVar8 = nodeVar1;

	if ( ( ( nodeVar7.w > 0.0 ) && ( nodeVar1.w >= 0.0 ) ) ) {

		nodeVar9 = textureLoad( nodeUniform4, nodeConst0, u32( 0u ) ).xy;
		nodeVar10 = vec3<f32>( nodeVar9, ( ( 1.0 - abs( nodeVar9.x ) ) - abs( nodeVar9.y ) ) );

		if ( ( nodeVar10.x >= 0.0 ) ) {

			let nodeConst10 = max( ( - nodeVar10.z ), 0.0 );
			nodeVar11 = ( - nodeConst10 );

		} else {

			let nodeConst10 = max( ( - nodeVar10.z ), 0.0 );
			nodeVar11 = nodeConst10;

		}

		nodeVar10.x = ( nodeVar10.x + nodeVar11 );

		if ( ( nodeVar10.y >= 0.0 ) ) {

			let nodeConst10 = max( ( - nodeVar10.z ), 0.0 );
			nodeVar12 = ( - nodeConst10 );

		} else {

			let nodeConst10 = max( ( - nodeVar10.z ), 0.0 );
			nodeVar12 = nodeConst10;

		}

		nodeVar10.y = ( nodeVar10.y + nodeVar12 );
		nodeVar13 = vec4<f32>( normalize( nodeVar10 ), 1.0 );
		nodeVar14 = dot( nodeVar1.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
		nodeVar15 = nodeVar1.w;
		nodeVar16 = bool( object.nodeUniform5 );

		if ( nodeVar16 ) {

			nodeVar17 = vec2<f32>( 0.0, 0.0 );

			for ( var y : i32 = -1; y <= 1; y ++ ) {

				for ( var x : i32 = -1; x <= 1; x ++ ) {

					let nodeConst11 = vec2<i32>( object.nodeUniform2 );
					nodeVar18 = clamp( ( nodeConst0 + vec2<i32>( x, y ) ), vec2<i32>( 0, 0 ), ( nodeConst11 - vec2<i32>( i32( 1.0 ) ) ) );
					nodeVar19 = textureLoad( nodeUniform0, nodeVar18, u32( 0u ) );
					nodeVar20 = nodeVar19.w;
					nodeVar21 = textureLoad( nodeUniform3, nodeVar18, u32( 0u ) ).xy;
					nodeVar22 = nodeVar21;

					if ( ( ( nodeVar20 >= 0.0 ) && ( vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeVar18.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeVar18.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar22.x ) ), floor( ( nodeVar22.y / 256.0 ) ) ).w == nodeVar7.w ) ) ) {

						let nodeConst12 = ( ( 2.0 - abs( f32( x ) ) ) * ( 2.0 - abs( f32( y ) ) ) );
						nodeVar17 = ( nodeVar17 + vec2<f32>( ( ( nodeVar20 * nodeVar20 ) * nodeConst12 ), nodeConst12 ) );
						

					}


				}

			}

			nodeVar15 = sqrt( ( nodeVar17.x / max( nodeVar17.y, 0.000001 ) ) );
			

		}

		nodeVar23 = ( 1.0 / ( ( object.nodeUniform6 * nodeVar15 ) + 0.000001 ) );
		nodeVar24 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar25 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar26 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar27 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar28 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar29 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar30 = vec3<f32>( 0.0, 0.0, 0.0 );

		for ( var y : i32 = -1; y <= 1; y ++ ) {

			for ( var x : i32 = -1; x <= 1; x ++ ) {

				nodeVar31 = f32( x );
				nodeVar32 = f32( y );
				nodeVar33 = ( ( ( 2.0 - abs( nodeVar31 ) ) / 4.0 ) * ( ( 2.0 - abs( nodeVar32 ) ) / 4.0 ) );
				nodeVar34 = ( nodeConst0 + ( vec2<i32>( x, y ) * vec2<i32>( object.nodeUniform7 ) ) );
				let nodeConst11 = vec2<i32>( object.nodeUniform2 );

				if ( ( ( ( ( nodeVar34.x >= 0 ) && ( nodeVar34.y >= 0 ) ) && ( nodeVar34.x < nodeConst11.x ) ) && ( nodeVar34.y < nodeConst11.y ) ) ) {

					nodeVar35 = textureLoad( nodeUniform3, nodeVar34, u32( 0u ) ).xy;
					nodeVar36 = nodeVar35;
					nodeVar37 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeVar34.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeVar34.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar36.x ) ), floor( ( nodeVar36.y / 256.0 ) ) );
					nodeVar38 = textureLoad( nodeUniform0, nodeVar34, u32( 0u ) );
					nodeVar39 = nodeVar38;

					if ( ( ( nodeVar37.w == nodeVar7.w ) && ( nodeVar39.w >= 0.0 ) ) ) {

						nodeVar40 = textureLoad( nodeUniform4, nodeVar34, u32( 0u ) ).xy;
						nodeVar41 = vec3<f32>( nodeVar40, ( ( 1.0 - abs( nodeVar40.x ) ) - abs( nodeVar40.y ) ) );

						if ( ( nodeVar41.x >= 0.0 ) ) {

							let nodeConst13 = max( ( - nodeVar41.z ), 0.0 );
							nodeVar42 = ( - nodeConst13 );

						} else {

							let nodeConst13 = max( ( - nodeVar41.z ), 0.0 );
							nodeVar42 = nodeConst13;

						}

						nodeVar41.x = ( nodeVar41.x + nodeVar42 );

						if ( ( nodeVar41.y >= 0.0 ) ) {

							let nodeConst13 = max( ( - nodeVar41.z ), 0.0 );
							nodeVar43 = ( - nodeConst13 );

						} else {

							let nodeConst13 = max( ( - nodeVar41.z ), 0.0 );
							nodeVar43 = nodeConst13;

						}

						nodeVar41.y = ( nodeVar41.y + nodeVar43 );
						nodeVar44 = vec4<f32>( normalize( nodeVar41 ), 1.0 );
						nodeVar45 = ( abs( ( dot( nodeVar39.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - nodeVar14 ) ) * nodeVar23 );
						let nodeConst14 = ( nodeVar37.xyz - nodeVar7.xyz );
						nodeVar46 = ( ( pow( max( dot( nodeVar13.xyz, nodeVar44.xyz ), 0.0 ), object.nodeUniform8 ) * exp( ( - ( ( ( abs( dot( nodeVar13.xyz, nodeConst14 ) ) / ( length( nodeConst14 ) + 1e-9 ) ) / object.nodeUniform9 ) + nodeVar45 ) ) ) ) * nodeVar33 );
						nodeVar47 = ( ( nodeVar46 * nodeVar46 ) * ( nodeVar39.w * nodeVar39.w ) );
						nodeVar24 = ( nodeVar24 + vec3<f32>( nodeVar46, ( nodeVar46 * nodeVar31 ), ( nodeVar46 * nodeVar32 ) ) );
						nodeVar26 = ( nodeVar26 + ( nodeVar39.xyz * vec3<f32>( nodeVar46 ) ) );
						nodeVar29 = ( nodeVar29 + vec3<f32>( nodeVar47, ( nodeVar47 * nodeVar31 ), ( nodeVar47 * nodeVar32 ) ) );
						nodeVar25 = ( nodeVar25 + vec3<f32>( ( nodeVar46 * ( nodeVar31 * nodeVar31 ) ), ( nodeVar46 * ( nodeVar31 * nodeVar32 ) ), ( nodeVar46 * ( nodeVar32 * nodeVar32 ) ) ) );
						nodeVar27 = ( nodeVar27 + ( nodeVar39.xyz * vec3<f32>( ( nodeVar46 * nodeVar31 ) ) ) );
						nodeVar28 = ( nodeVar28 + ( nodeVar39.xyz * vec3<f32>( ( nodeVar46 * nodeVar32 ) ) ) );
						nodeVar30 = ( nodeVar30 + vec3<f32>( ( nodeVar47 * ( nodeVar31 * nodeVar31 ) ), ( nodeVar47 * ( nodeVar31 * nodeVar32 ) ), ( nodeVar47 * ( nodeVar32 * nodeVar32 ) ) ) );
						

					}

					

				}


			}

		}


		if ( ( nodeVar24.x > 0.0 ) ) {

			let nodeConst15 = ( nodeVar24.x * 0.1 );
			let nodeConst16 = ( nodeVar25.x + nodeConst15 );
			let nodeConst17 = ( nodeVar25.z + nodeConst15 );
			nodeVar48 = vec3<f32>( ( ( nodeConst16 * nodeConst17 ) - ( nodeVar25.y * nodeVar25.y ) ), ( ( nodeVar24.z * nodeVar25.y ) - ( nodeVar24.y * nodeConst17 ) ), ( ( nodeVar24.y * nodeVar25.y ) - ( nodeVar24.z * nodeConst16 ) ) );
			nodeVar48 = ( nodeVar48 / vec3<f32>( ( ( ( nodeVar24.x * nodeVar48.x ) + ( nodeVar24.y * nodeVar48.y ) ) + ( nodeVar24.z * nodeVar48.z ) ) ) );
			nodeVar8 = vec4<f32>( max( ( ( ( nodeVar26 * vec3<f32>( nodeVar48.x ) ) + ( nodeVar27 * vec3<f32>( nodeVar48.y ) ) ) + ( nodeVar28 * vec3<f32>( nodeVar48.z ) ) ), vec3<f32>( 0.0 ) ), sqrt( max( ( ( ( ( ( ( ( nodeVar48.x * nodeVar48.x ) * nodeVar29.x ) + ( ( nodeVar48.y * nodeVar48.y ) * nodeVar30.x ) ) + ( ( nodeVar48.z * nodeVar48.z ) * nodeVar30.z ) ) + ( ( ( nodeVar48.x * nodeVar48.y ) * nodeVar29.y ) * 2.0 ) ) + ( ( ( nodeVar48.x * nodeVar48.z ) * nodeVar29.z ) * 2.0 ) ) + ( ( ( nodeVar48.y * nodeVar48.z ) * nodeVar30.y ) * 2.0 ) ), 0.0 ) ) );
			

		}

		

	}

	nodeVar49 = textureLoad( nodeUniform3, nodeConst0, u32( 0u ) ).xy;

	// result

	output.color = vec4<f32>( nodeVar8.xyz, ( 1.0 / max( ( nodeVar49.y - ( floor( ( nodeVar49.y / 256.0 ) ) * 256.0 ) ), 1.0 ) ) );

	return output;

}
