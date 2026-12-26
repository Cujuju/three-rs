// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct StructType0 {
	m0 : vec4<f32>,
	m1 : vec4<f32>
};

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : vec4<f32>,
	
};
var<private> output : OutputType;

// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform4_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform4 : texture_2d<f32>;
@binding( 7 ) @group( 0 ) var nodeUniform5_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform5 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : vec2<f32>,
	nodeUniform6 : u32,
	nodeUniform7 : f32,
	nodeUniform8 : i32,
	nodeUniform9 : f32,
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
var<private> nodeVar8 : f32;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : vec3<f32>;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : bool;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec2<i32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : vec3<f32>;
var<private> nodeVar30 : vec3<f32>;
var<private> nodeVar31 : vec3<f32>;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : vec2<i32>;
var<private> nodeVar38 : vec2<f32>;
var<private> nodeVar39 : vec2<f32>;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : vec4<f32>;
var<private> nodeVar42 : vec4<f32>;
var<private> nodeVar43 : vec2<f32>;
var<private> nodeVar44 : vec3<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : vec4<f32>;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : vec4<f32>;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : f32;
var<private> nodeVar52 : StructType0;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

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

	if ( ( nodeVar7.w > 0.0 ) ) {

		nodeVar9 = textureLoad( nodeUniform4, nodeConst0, u32( 0u ) );
		nodeVar8 = sqrt( max( nodeVar9.w, 0.0 ) );

	} else {

		nodeVar8 = -1.0;

	}

	nodeVar10 = vec4<f32>( nodeVar1.xyz, nodeVar8 );
	nodeVar11 = vec4<f32>( nodeVar1.w, 0.0, 0.0, 0.0 );
	nodeVar12 = nodeVar10;
	nodeVar13 = nodeVar11;

	if ( ( ( nodeVar7.w > 0.0 ) && ( nodeVar10.w >= 0.0 ) ) ) {

		nodeVar14 = textureLoad( nodeUniform5, nodeConst0, u32( 0u ) ).xy;
		nodeVar15 = vec3<f32>( nodeVar14, ( ( 1.0 - abs( nodeVar14.x ) ) - abs( nodeVar14.y ) ) );

		if ( ( nodeVar15.x >= 0.0 ) ) {

			let nodeConst10 = max( ( - nodeVar15.z ), 0.0 );
			nodeVar16 = ( - nodeConst10 );

		} else {

			let nodeConst10 = max( ( - nodeVar15.z ), 0.0 );
			nodeVar16 = nodeConst10;

		}

		nodeVar15.x = ( nodeVar15.x + nodeVar16 );

		if ( ( nodeVar15.y >= 0.0 ) ) {

			let nodeConst10 = max( ( - nodeVar15.z ), 0.0 );
			nodeVar17 = ( - nodeConst10 );

		} else {

			let nodeConst10 = max( ( - nodeVar15.z ), 0.0 );
			nodeVar17 = nodeConst10;

		}

		nodeVar15.y = ( nodeVar15.y + nodeVar17 );
		nodeVar18 = vec4<f32>( normalize( nodeVar15 ), 1.0 );
		nodeVar19 = dot( nodeVar10.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
		nodeVar20 = nodeVar10.w;
		nodeVar21 = bool( object.nodeUniform6 );

		if ( nodeVar21 ) {

			nodeVar22 = vec2<f32>( 0.0, 0.0 );

			for ( var y : i32 = -1; y <= 1; y ++ ) {

				for ( var x : i32 = -1; x <= 1; x ++ ) {

					let nodeConst11 = vec2<i32>( object.nodeUniform2 );
					nodeVar23 = clamp( ( nodeConst0 + vec2<i32>( x, y ) ), vec2<i32>( 0, 0 ), ( nodeConst11 - vec2<i32>( i32( 1.0 ) ) ) );
					nodeVar24 = textureLoad( nodeUniform0, nodeVar23, u32( 0u ) );
					nodeVar25 = nodeVar24.w;
					nodeVar26 = textureLoad( nodeUniform3, nodeVar23, u32( 0u ) ).xy;
					nodeVar27 = nodeVar26;

					if ( ( ( nodeVar25 >= 0.0 ) && ( vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeVar23.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeVar23.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar27.x ) ), floor( ( nodeVar27.y / 256.0 ) ) ).w == nodeVar7.w ) ) ) {

						let nodeConst12 = ( ( 2.0 - abs( f32( x ) ) ) * ( 2.0 - abs( f32( y ) ) ) );
						nodeVar22 = ( nodeVar22 + vec2<f32>( ( ( nodeVar25 * nodeVar25 ) * nodeConst12 ), nodeConst12 ) );
						

					}


				}

			}

			nodeVar20 = sqrt( ( nodeVar22.x / max( nodeVar22.y, 0.000001 ) ) );
			

		}

		nodeVar28 = ( 1.0 / ( ( object.nodeUniform7 * nodeVar20 ) + 0.000001 ) );
		nodeVar29 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar30 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar31 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar32 = 0.0;
		nodeVar33 = 0.0;

		for ( var y : i32 = -1; y <= 1; y ++ ) {

			for ( var x : i32 = -1; x <= 1; x ++ ) {

				nodeVar34 = f32( x );
				nodeVar35 = f32( y );
				nodeVar36 = ( 1.0 * 1.0 );
				nodeVar37 = ( nodeConst0 + ( vec2<i32>( x, y ) * vec2<i32>( object.nodeUniform8 ) ) );
				let nodeConst11 = vec2<i32>( object.nodeUniform2 );

				if ( ( ( ( ( nodeVar37.x >= 0 ) && ( nodeVar37.y >= 0 ) ) && ( nodeVar37.x < nodeConst11.x ) ) && ( nodeVar37.y < nodeConst11.y ) ) ) {

					nodeVar38 = textureLoad( nodeUniform3, nodeVar37, u32( 0u ) ).xy;
					nodeVar39 = nodeVar38;
					nodeVar40 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeVar37.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeVar37.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar39.x ) ), floor( ( nodeVar39.y / 256.0 ) ) );
					nodeVar41 = textureLoad( nodeUniform0, nodeVar37, u32( 0u ) );
					nodeVar42 = nodeVar41;
					let nodeConst13 = vec4<f32>( nodeVar42.xyz, nodeVar20 );

					if ( ( ( nodeVar40.w == nodeVar7.w ) && ( nodeConst13.w >= 0.0 ) ) ) {

						nodeVar43 = textureLoad( nodeUniform5, nodeVar37, u32( 0u ) ).xy;
						nodeVar44 = vec3<f32>( nodeVar43, ( ( 1.0 - abs( nodeVar43.x ) ) - abs( nodeVar43.y ) ) );

						if ( ( nodeVar44.x >= 0.0 ) ) {

							let nodeConst14 = max( ( - nodeVar44.z ), 0.0 );
							nodeVar45 = ( - nodeConst14 );

						} else {

							let nodeConst14 = max( ( - nodeVar44.z ), 0.0 );
							nodeVar45 = nodeConst14;

						}

						nodeVar44.x = ( nodeVar44.x + nodeVar45 );

						if ( ( nodeVar44.y >= 0.0 ) ) {

							let nodeConst14 = max( ( - nodeVar44.z ), 0.0 );
							nodeVar46 = ( - nodeConst14 );

						} else {

							let nodeConst14 = max( ( - nodeVar44.z ), 0.0 );
							nodeVar46 = nodeConst14;

						}

						nodeVar44.y = ( nodeVar44.y + nodeVar46 );
						nodeVar47 = vec4<f32>( normalize( nodeVar44 ), 1.0 );
						nodeVar48 = ( abs( ( dot( nodeConst13.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - nodeVar19 ) ) * nodeVar28 );
						nodeVar49 = vec4<f32>( nodeVar42.w, 0.0, 0.0, 0.0 );
						let nodeConst15 = ( nodeVar40.xyz - nodeVar7.xyz );
						nodeVar50 = ( ( pow( max( dot( nodeVar18.xyz, nodeVar47.xyz ), 0.0 ), object.nodeUniform9 ) * exp( ( - ( ( ( abs( dot( nodeVar18.xyz, nodeConst15 ) ) / ( length( nodeConst15 ) + 1e-9 ) ) / object.nodeUniform10 ) + nodeVar48 ) ) ) ) * nodeVar36 );
						nodeVar51 = ( ( nodeVar50 * nodeVar50 ) * ( nodeConst13.w * nodeConst13.w ) );
						nodeVar29 = ( nodeVar29 + vec3<f32>( nodeVar50, ( nodeVar50 * nodeVar34 ), ( nodeVar50 * nodeVar35 ) ) );
						nodeVar30 = ( nodeVar30 + ( nodeConst13.xyz * vec3<f32>( nodeVar50 ) ) );
						nodeVar31 = ( nodeVar31 + vec3<f32>( nodeVar51, ( nodeVar51 * nodeVar34 ), ( nodeVar51 * nodeVar35 ) ) );
						nodeVar32 = ( nodeVar32 + ( nodeVar50 * nodeVar49.x ) );
						nodeVar33 = ( nodeVar33 + ( ( nodeVar50 * nodeVar50 ) * ( nodeVar49.y * nodeVar49.y ) ) );
						

					}

					

				}


			}

		}


		if ( ( nodeVar29.x > 0.0 ) ) {

			nodeVar12 = vec4<f32>( ( nodeVar30 / vec3<f32>( nodeVar29.x ) ), ( sqrt( nodeVar31.x ) / nodeVar29.x ) );
			nodeVar13 = vec4<f32>( ( nodeVar32 / nodeVar29.x ), 1000.0, 0.0, 0.0 );
			

		}

		

	}

	nodeVar52 = StructType0( nodeVar12, nodeVar13 );
	output.m0 = nodeVar52.m0;
	output.m1 = nodeVar52.m1;

	// result

	return output;

}
