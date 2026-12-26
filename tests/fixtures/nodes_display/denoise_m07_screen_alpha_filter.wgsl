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
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : vec3<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : bool;
var<private> nodeVar20 : vec2<f32>;
var<private> nodeVar21 : vec2<i32>;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : vec2<f32>;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : vec3<f32>;
var<private> nodeVar29 : vec3<f32>;
var<private> nodeVar30 : vec3<f32>;
var<private> nodeVar31 : vec3<f32>;
var<private> nodeVar32 : vec3<f32>;
var<private> nodeVar33 : vec3<f32>;
var<private> nodeVar34 : vec3<f32>;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : vec2<i32>;
var<private> nodeVar41 : vec2<f32>;
var<private> nodeVar42 : vec2<f32>;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : vec4<f32>;
var<private> nodeVar46 : vec2<f32>;
var<private> nodeVar47 : vec3<f32>;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : vec4<f32>;
var<private> nodeVar51 : f32;
var<private> nodeVar52 : vec2<f32>;
var<private> nodeVar53 : vec2<f32>;
var<private> nodeVar54 : f32;
var<private> nodeVar55 : f32;
var<private> nodeVar56 : vec3<f32>;
var<private> nodeVar57 : StructType0;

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
	nodeVar8 = textureLoad( nodeUniform4, nodeConst0, u32( 0u ) ).xy;
	nodeVar9 = nodeVar8;
	nodeVar10 = nodeVar1;
	nodeVar11 = nodeVar9;

	if ( ( ( nodeVar7.w > 0.0 ) && ( nodeVar1.w >= 0.0 ) ) ) {

		nodeVar12 = textureLoad( nodeUniform5, nodeConst0, u32( 0u ) ).xy;
		nodeVar13 = vec3<f32>( nodeVar12, ( ( 1.0 - abs( nodeVar12.x ) ) - abs( nodeVar12.y ) ) );

		if ( ( nodeVar13.x >= 0.0 ) ) {

			let nodeConst10 = max( ( - nodeVar13.z ), 0.0 );
			nodeVar14 = ( - nodeConst10 );

		} else {

			let nodeConst10 = max( ( - nodeVar13.z ), 0.0 );
			nodeVar14 = nodeConst10;

		}

		nodeVar13.x = ( nodeVar13.x + nodeVar14 );

		if ( ( nodeVar13.y >= 0.0 ) ) {

			let nodeConst10 = max( ( - nodeVar13.z ), 0.0 );
			nodeVar15 = ( - nodeConst10 );

		} else {

			let nodeConst10 = max( ( - nodeVar13.z ), 0.0 );
			nodeVar15 = nodeConst10;

		}

		nodeVar13.y = ( nodeVar13.y + nodeVar15 );
		nodeVar16 = vec4<f32>( normalize( nodeVar13 ), 1.0 );
		nodeVar17 = dot( nodeVar1.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
		nodeVar18 = nodeVar1.w;
		nodeVar19 = bool( object.nodeUniform6 );

		if ( nodeVar19 ) {

			nodeVar20 = vec2<f32>( 0.0, 0.0 );

			for ( var y : i32 = -1; y <= 1; y ++ ) {

				for ( var x : i32 = -1; x <= 1; x ++ ) {

					let nodeConst11 = vec2<i32>( object.nodeUniform2 );
					nodeVar21 = clamp( ( nodeConst0 + vec2<i32>( x, y ) ), vec2<i32>( 0, 0 ), ( nodeConst11 - vec2<i32>( i32( 1.0 ) ) ) );
					nodeVar22 = textureLoad( nodeUniform0, nodeVar21, u32( 0u ) );
					nodeVar23 = nodeVar22.w;
					nodeVar24 = textureLoad( nodeUniform3, nodeVar21, u32( 0u ) ).xy;
					nodeVar25 = nodeVar24;

					if ( ( ( nodeVar23 >= 0.0 ) && ( vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeVar21.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeVar21.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar25.x ) ), floor( ( nodeVar25.y / 256.0 ) ) ).w == nodeVar7.w ) ) ) {

						let nodeConst12 = ( ( 2.0 - abs( f32( x ) ) ) * ( 2.0 - abs( f32( y ) ) ) );
						nodeVar20 = ( nodeVar20 + vec2<f32>( ( ( nodeVar23 * nodeVar23 ) * nodeConst12 ), nodeConst12 ) );
						

					}


				}

			}

			nodeVar18 = sqrt( ( nodeVar20.x / max( nodeVar20.y, 0.000001 ) ) );
			

		}

		nodeVar26 = ( 1.0 / ( ( object.nodeUniform7 * nodeVar18 ) + 0.000001 ) );
		nodeVar27 = ( 1.0 / ( ( object.nodeUniform7 * nodeVar9.y ) + 0.000001 ) );
		nodeVar28 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar29 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar30 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar31 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar32 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar33 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar34 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar35 = 0.0;
		nodeVar36 = 0.0;

		for ( var y : i32 = -1; y <= 1; y ++ ) {

			for ( var x : i32 = -1; x <= 1; x ++ ) {

				nodeVar37 = f32( x );
				nodeVar38 = f32( y );
				nodeVar39 = ( ( ( 2.0 - abs( nodeVar37 ) ) / 4.0 ) * ( ( 2.0 - abs( nodeVar38 ) ) / 4.0 ) );
				nodeVar40 = ( nodeConst0 + ( vec2<i32>( x, y ) * vec2<i32>( object.nodeUniform8 ) ) );
				let nodeConst11 = vec2<i32>( object.nodeUniform2 );

				if ( ( ( ( ( nodeVar40.x >= 0 ) && ( nodeVar40.y >= 0 ) ) && ( nodeVar40.x < nodeConst11.x ) ) && ( nodeVar40.y < nodeConst11.y ) ) ) {

					nodeVar41 = textureLoad( nodeUniform3, nodeVar40, u32( 0u ) ).xy;
					nodeVar42 = nodeVar41;
					nodeVar43 = vec4<f32>( ( ( ( nodeVar2 + ( nodeVar3 * vec3<f32>( f32( ( nodeVar40.x - nodeConst0.x ) ) ) ) ) + ( nodeVar4 * vec3<f32>( f32( ( nodeVar40.y - nodeConst0.y ) ) ) ) ) * vec3<f32>( nodeVar42.x ) ), floor( ( nodeVar42.y / 256.0 ) ) );
					nodeVar44 = textureLoad( nodeUniform0, nodeVar40, u32( 0u ) );
					nodeVar45 = nodeVar44;

					if ( ( ( nodeVar43.w == nodeVar7.w ) && ( nodeVar45.w >= 0.0 ) ) ) {

						nodeVar46 = textureLoad( nodeUniform5, nodeVar40, u32( 0u ) ).xy;
						nodeVar47 = vec3<f32>( nodeVar46, ( ( 1.0 - abs( nodeVar46.x ) ) - abs( nodeVar46.y ) ) );

						if ( ( nodeVar47.x >= 0.0 ) ) {

							let nodeConst13 = max( ( - nodeVar47.z ), 0.0 );
							nodeVar48 = ( - nodeConst13 );

						} else {

							let nodeConst13 = max( ( - nodeVar47.z ), 0.0 );
							nodeVar48 = nodeConst13;

						}

						nodeVar47.x = ( nodeVar47.x + nodeVar48 );

						if ( ( nodeVar47.y >= 0.0 ) ) {

							let nodeConst13 = max( ( - nodeVar47.z ), 0.0 );
							nodeVar49 = ( - nodeConst13 );

						} else {

							let nodeConst13 = max( ( - nodeVar47.z ), 0.0 );
							nodeVar49 = nodeConst13;

						}

						nodeVar47.y = ( nodeVar47.y + nodeVar49 );
						nodeVar50 = vec4<f32>( normalize( nodeVar47 ), 1.0 );
						nodeVar51 = ( abs( ( dot( nodeVar45.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) - nodeVar17 ) ) * nodeVar26 );
						nodeVar52 = textureLoad( nodeUniform4, nodeVar40, u32( 0u ) ).xy;
						nodeVar53 = nodeVar52;
						nodeVar51 = ( nodeVar51 + ( abs( ( nodeVar53.x - nodeVar9.x ) ) * nodeVar27 ) );
						let nodeConst14 = ( nodeVar43.xyz - nodeVar7.xyz );
						nodeVar54 = ( ( pow( max( dot( nodeVar16.xyz, nodeVar50.xyz ), 0.0 ), object.nodeUniform9 ) * exp( ( - ( ( ( abs( dot( nodeVar16.xyz, nodeConst14 ) ) / ( length( nodeConst14 ) + 1e-9 ) ) / object.nodeUniform10 ) + nodeVar51 ) ) ) ) * nodeVar39 );
						nodeVar55 = ( ( nodeVar54 * nodeVar54 ) * ( nodeVar45.w * nodeVar45.w ) );
						nodeVar28 = ( nodeVar28 + vec3<f32>( nodeVar54, ( nodeVar54 * nodeVar37 ), ( nodeVar54 * nodeVar38 ) ) );
						nodeVar30 = ( nodeVar30 + ( nodeVar45.xyz * vec3<f32>( nodeVar54 ) ) );
						nodeVar33 = ( nodeVar33 + vec3<f32>( nodeVar55, ( nodeVar55 * nodeVar37 ), ( nodeVar55 * nodeVar38 ) ) );
						nodeVar29 = ( nodeVar29 + vec3<f32>( ( nodeVar54 * ( nodeVar37 * nodeVar37 ) ), ( nodeVar54 * ( nodeVar37 * nodeVar38 ) ), ( nodeVar54 * ( nodeVar38 * nodeVar38 ) ) ) );
						nodeVar31 = ( nodeVar31 + ( nodeVar45.xyz * vec3<f32>( ( nodeVar54 * nodeVar37 ) ) ) );
						nodeVar32 = ( nodeVar32 + ( nodeVar45.xyz * vec3<f32>( ( nodeVar54 * nodeVar38 ) ) ) );
						nodeVar34 = ( nodeVar34 + vec3<f32>( ( nodeVar55 * ( nodeVar37 * nodeVar37 ) ), ( nodeVar55 * ( nodeVar37 * nodeVar38 ) ), ( nodeVar55 * ( nodeVar38 * nodeVar38 ) ) ) );
						nodeVar35 = ( nodeVar35 + ( nodeVar54 * nodeVar53.x ) );
						nodeVar36 = ( nodeVar36 + ( ( nodeVar54 * nodeVar54 ) * ( nodeVar53.y * nodeVar53.y ) ) );
						

					}

					

				}


			}

		}


		if ( ( nodeVar28.x > 0.0 ) ) {

			let nodeConst15 = ( nodeVar28.x * 0.1 );
			let nodeConst16 = ( nodeVar29.x + nodeConst15 );
			let nodeConst17 = ( nodeVar29.z + nodeConst15 );
			nodeVar56 = vec3<f32>( ( ( nodeConst16 * nodeConst17 ) - ( nodeVar29.y * nodeVar29.y ) ), ( ( nodeVar28.z * nodeVar29.y ) - ( nodeVar28.y * nodeConst17 ) ), ( ( nodeVar28.y * nodeVar29.y ) - ( nodeVar28.z * nodeConst16 ) ) );
			nodeVar56 = ( nodeVar56 / vec3<f32>( ( ( ( nodeVar28.x * nodeVar56.x ) + ( nodeVar28.y * nodeVar56.y ) ) + ( nodeVar28.z * nodeVar56.z ) ) ) );
			nodeVar10 = vec4<f32>( max( ( ( ( nodeVar30 * vec3<f32>( nodeVar56.x ) ) + ( nodeVar31 * vec3<f32>( nodeVar56.y ) ) ) + ( nodeVar32 * vec3<f32>( nodeVar56.z ) ) ), vec3<f32>( 0.0 ) ), sqrt( max( ( ( ( ( ( ( ( nodeVar56.x * nodeVar56.x ) * nodeVar33.x ) + ( ( nodeVar56.y * nodeVar56.y ) * nodeVar34.x ) ) + ( ( nodeVar56.z * nodeVar56.z ) * nodeVar34.z ) ) + ( ( ( nodeVar56.x * nodeVar56.y ) * nodeVar33.y ) * 2.0 ) ) + ( ( ( nodeVar56.x * nodeVar56.z ) * nodeVar33.z ) * 2.0 ) ) + ( ( ( nodeVar56.y * nodeVar56.z ) * nodeVar34.y ) * 2.0 ) ), 0.0 ) ) );
			nodeVar11 = vec4<f32>( ( nodeVar35 / nodeVar28.x ), ( sqrt( nodeVar36 ) / nodeVar28.x ), 0.0, 0.0 ).xy;
			

		}

		

	}

	nodeVar57 = StructType0( nodeVar10, vec4<f32>( vec3<f32>( nodeVar11, 0.0 ), 1.0 ) );
	output.m0 = nodeVar57.m0;
	output.m1 = nodeVar57.m1;

	// result

	return output;

}
