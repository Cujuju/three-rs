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
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : i32,
	nodeUniform10 : f32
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
var<private> nodeVar9 : vec4<f32>;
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
var<private> nodeVar24 : f32;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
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
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : vec3<f32>;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : vec4<f32>;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : f32;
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

		nodeVar9 = textureLoad( nodeUniform4, nodeConst0, u32( 0u ) );
		nodeVar10 = vec3<f32>( nodeVar9.xy, ( ( 1.0 - abs( nodeVar9.xy.x ) ) - abs( nodeVar9.xy.y ) ) );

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
		nodeVar13 = vec4<f32>( normalize( nodeVar10 ), nodeVar9.z );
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
		let nodeConst13 = ( nodeVar13.w * nodeVar13.w );
		let nodeConst14 = max( atan( ( nodeConst13 * 1.5 ) ), 0.02 );
		nodeVar24 = max( object.nodeUniform7, min( ( 1.386 / ( nodeConst14 * nodeConst14 ) ), 2048.0 ) );
		nodeVar25 = textureLoad( nodeUniform4, nodeConst0, u32( 0u ) );
		nodeVar26 = nodeVar25.w;
		nodeVar27 = max( ( ( ( nodeConst13 * 1.7 ) * nodeVar26 ) * object.nodeUniform8 ), 0.5 );
		nodeVar28 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar29 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar30 = vec3<f32>( 0.0, 0.0, 0.0 );

		for ( var y : i32 = -1; y <= 1; y ++ ) {

			for ( var x : i32 = -1; x <= 1; x ++ ) {

				nodeVar31 = f32( x );
				nodeVar32 = f32( y );
				nodeVar33 = ( 1.0 * 1.0 );
				nodeVar34 = ( nodeConst0 + ( vec2<i32>( x, y ) * vec2<i32>( object.nodeUniform9 ) ) );
				let nodeConst11 = vec2<i32>( object.nodeUniform2 );

				if ( ( ( ( ( nodeVar34.x >= 0 ) && ( nodeVar34.y >= 0 ) ) && ( nodeVar34.x < nodeConst11.x ) ) && ( nodeVar34.y < nodeConst11.y ) ) ) {

					nodeVar35 = textureLoad( nodeUniform3, nodeVar34, u32( 0u ) ).xy;
					nodeVar36 = nodeVar35;
					nodeVar37 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeVar34.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeVar34.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar36.x ) ), floor( ( nodeVar36.y / 256.0 ) ) );
					nodeVar38 = textureLoad( nodeUniform0, nodeVar34, u32( 0u ) );
					nodeVar39 = nodeVar38;

					if ( ( ( nodeVar37.w == nodeVar7.w ) && ( nodeVar39.w >= 0.0 ) ) ) {

						nodeVar40 = textureLoad( nodeUniform4, nodeVar34, u32( 0u ) );
						nodeVar41 = vec3<f32>( nodeVar40.xy, ( ( 1.0 - abs( nodeVar40.xy.x ) ) - abs( nodeVar40.xy.y ) ) );

						if ( ( nodeVar41.x >= 0.0 ) ) {

							let nodeConst15 = max( ( - nodeVar41.z ), 0.0 );
							nodeVar42 = ( - nodeConst15 );

						} else {

							let nodeConst15 = max( ( - nodeVar41.z ), 0.0 );
							nodeVar42 = nodeConst15;

						}

						nodeVar41.x = ( nodeVar41.x + nodeVar42 );

						if ( ( nodeVar41.y >= 0.0 ) ) {

							let nodeConst15 = max( ( - nodeVar41.z ), 0.0 );
							nodeVar43 = ( - nodeConst15 );

						} else {

							let nodeConst15 = max( ( - nodeVar41.z ), 0.0 );
							nodeVar43 = nodeConst15;

						}

						nodeVar41.y = ( nodeVar41.y + nodeVar43 );
						nodeVar44 = vec4<f32>( normalize( nodeVar41 ), nodeVar40.z );
						nodeVar45 = ( abs( ( dot( nodeVar39.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - nodeVar14 ) ) * nodeVar23 );
						let nodeConst16 = ( nodeVar37.xyz - nodeVar7.xyz );
						let nodeConst17 = ( vec2<f32>( nodeVar31, nodeVar32 ) * vec2<f32>( f32( object.nodeUniform9 ) ) );
						nodeVar46 = textureLoad( nodeUniform4, nodeVar34, u32( 0u ) );
						nodeVar47 = ( ( pow( max( dot( nodeVar13.xyz, nodeVar44.xyz ), 0.0 ), nodeVar24 ) * exp( ( - ( ( ( ( ( ( abs( dot( nodeVar13.xyz, nodeConst16 ) ) / ( length( nodeConst16 ) + 1e-9 ) ) / object.nodeUniform10 ) + nodeVar45 ) + ( abs( ( nodeVar44.w - nodeVar13.w ) ) * 20.0 ) ) + ( dot( nodeConst17, nodeConst17 ) / ( nodeVar27 * nodeVar27 ) ) ) + ( abs( ( nodeVar46.w - nodeVar26 ) ) * 8.0 ) ) ) ) ) * nodeVar33 );
						nodeVar48 = ( ( nodeVar47 * nodeVar47 ) * ( nodeVar39.w * nodeVar39.w ) );
						nodeVar28 = ( nodeVar28 + vec3<f32>( nodeVar47, ( nodeVar47 * nodeVar31 ), ( nodeVar47 * nodeVar32 ) ) );
						nodeVar29 = ( nodeVar29 + ( nodeVar39.xyz * vec3<f32>( nodeVar47 ) ) );
						nodeVar30 = ( nodeVar30 + vec3<f32>( nodeVar48, ( nodeVar48 * nodeVar31 ), ( nodeVar48 * nodeVar32 ) ) );
						

					}

					

				}


			}

		}


		if ( ( nodeVar28.x > 0.0 ) ) {

			nodeVar8 = vec4<f32>( ( nodeVar29 / vec3<f32>( nodeVar28.x ) ), ( sqrt( nodeVar30.x ) / nodeVar28.x ) );
			

		}

		

	}

	nodeVar49 = textureLoad( nodeUniform3, nodeConst0, u32( 0u ) ).xy;

	// result

	output.color = vec4<f32>( nodeVar8.xyz, ( 1.0 / max( ( nodeVar49.y - ( floor( ( nodeVar49.y / 256.0 ) ) * 256.0 ) ), 1.0 ) ) );

	return output;

}
