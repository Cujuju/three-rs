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
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : vec2<i32>;
var<private> nodeVar31 : vec2<f32>;
var<private> nodeVar32 : vec2<f32>;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : vec4<f32>;
var<private> nodeVar36 : vec2<f32>;
var<private> nodeVar37 : vec3<f32>;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;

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

		for ( var y : i32 = -1; y <= 1; y ++ ) {

			for ( var x : i32 = -1; x <= 1; x ++ ) {

				nodeVar27 = f32( x );
				nodeVar28 = f32( y );
				nodeVar29 = ( 1.0 * 1.0 );
				nodeVar30 = ( nodeConst0 + ( vec2<i32>( x, y ) * vec2<i32>( object.nodeUniform7 ) ) );
				let nodeConst11 = vec2<i32>( object.nodeUniform2 );

				if ( ( ( ( ( nodeVar30.x >= 0 ) && ( nodeVar30.y >= 0 ) ) && ( nodeVar30.x < nodeConst11.x ) ) && ( nodeVar30.y < nodeConst11.y ) ) ) {

					nodeVar31 = textureLoad( nodeUniform3, nodeVar30, u32( 0u ) ).xy;
					nodeVar32 = nodeVar31;
					nodeVar33 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeVar30.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeVar30.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar32.x ) ), floor( ( nodeVar32.y / 256.0 ) ) );
					nodeVar34 = textureLoad( nodeUniform0, nodeVar30, u32( 0u ) );
					nodeVar35 = nodeVar34;

					if ( ( ( nodeVar33.w == nodeVar7.w ) && ( nodeVar35.w >= 0.0 ) ) ) {

						nodeVar36 = textureLoad( nodeUniform4, nodeVar30, u32( 0u ) ).xy;
						nodeVar37 = vec3<f32>( nodeVar36, ( ( 1.0 - abs( nodeVar36.x ) ) - abs( nodeVar36.y ) ) );

						if ( ( nodeVar37.x >= 0.0 ) ) {

							let nodeConst13 = max( ( - nodeVar37.z ), 0.0 );
							nodeVar38 = ( - nodeConst13 );

						} else {

							let nodeConst13 = max( ( - nodeVar37.z ), 0.0 );
							nodeVar38 = nodeConst13;

						}

						nodeVar37.x = ( nodeVar37.x + nodeVar38 );

						if ( ( nodeVar37.y >= 0.0 ) ) {

							let nodeConst13 = max( ( - nodeVar37.z ), 0.0 );
							nodeVar39 = ( - nodeConst13 );

						} else {

							let nodeConst13 = max( ( - nodeVar37.z ), 0.0 );
							nodeVar39 = nodeConst13;

						}

						nodeVar37.y = ( nodeVar37.y + nodeVar39 );
						nodeVar40 = vec4<f32>( normalize( nodeVar37 ), 1.0 );
						nodeVar41 = ( abs( ( dot( nodeVar35.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - nodeVar14 ) ) * nodeVar23 );
						let nodeConst14 = ( nodeVar33.xyz - nodeVar7.xyz );
						nodeVar42 = ( ( pow( max( dot( nodeVar13.xyz, nodeVar40.xyz ), 0.0 ), object.nodeUniform8 ) * exp( ( - ( ( ( abs( dot( nodeVar13.xyz, nodeConst14 ) ) / ( length( nodeConst14 ) + 1e-9 ) ) / object.nodeUniform9 ) + nodeVar41 ) ) ) ) * nodeVar29 );
						nodeVar43 = ( ( nodeVar42 * nodeVar42 ) * ( nodeVar35.w * nodeVar35.w ) );
						nodeVar24 = ( nodeVar24 + vec3<f32>( nodeVar42, ( nodeVar42 * nodeVar27 ), ( nodeVar42 * nodeVar28 ) ) );
						nodeVar25 = ( nodeVar25 + ( nodeVar35.xyz * vec3<f32>( nodeVar42 ) ) );
						nodeVar26 = ( nodeVar26 + vec3<f32>( nodeVar43, ( nodeVar43 * nodeVar27 ), ( nodeVar43 * nodeVar28 ) ) );
						

					}

					

				}


			}

		}


		if ( ( nodeVar24.x > 0.0 ) ) {

			nodeVar8 = vec4<f32>( ( nodeVar25 / vec3<f32>( nodeVar24.x ) ), ( sqrt( nodeVar26.x ) / nodeVar24.x ) );
			

		}

		

	}


	// result

	output.color = vec4<f32>( nodeVar8.xyz, 1.0 );

	return output;

}
