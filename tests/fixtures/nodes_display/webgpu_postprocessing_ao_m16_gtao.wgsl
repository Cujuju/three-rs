// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: f32
};
var<private> output : OutputStruct;

// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform1_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform1 : texture_depth_2d;
@binding( 3 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform7 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform4 : f32,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : f32,
	nodeUniform8 : vec2<f32>,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec2<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : vec2<u32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec2<u32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn tsl_repeatWrapping_float( coord: f32 ) -> f32 { return fract( coord ); }
fn tsl_coord_repeatS_repeatT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_repeatWrapping_float( coord.x ),
		tsl_repeatWrapping_float( coord.y )
	);

}

fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
fn fn0 ( uv : vec2<f32> ) -> f32 {

	


	return fract( ( sin( tsl_mod_float( dot( uv, vec2<f32>( 12.9898, 78.233 ) ), 3.141592653589793 ) ) * 43758.5453 ) );

}


fn fn31 ( clipPosition : vec4<f32> ) -> vec2<f32> {

	var nodeVar0 : vec2<f32>;

	nodeVar0 = ( ( ( clipPosition.xy / vec2<f32>( clipPosition.w ) ) * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) );

	return vec2<f32>( nodeVar0.x, ( 1.0 - nodeVar0.y ) );

}


fn fn143 ( uv : vec2<f32>, centerTexel : vec2<f32>, size : vec2<f32> ) -> bool {

	

	let nodeConst0 = floor( ( uv * size ) );

	return ( ( ( ( ( uv.x > 0.0 ) && ( uv.x < 1.0 ) ) && ( uv.y > 0.0 ) ) && ( uv.y < 1.0 ) ) && ( ( nodeConst0.x != centerTexel.x ) || ( nodeConst0.y != centerTexel.y ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = 0.0;
	nodeVar1 = nodeVarying0;

	if ( ( object.nodeUniform0 < 1.0 ) ) {

		nodeVar2 = vec4<f32>( textureGather( nodeUniform1, nodeUniform1_sampler, nodeVarying0) );
		let nodeConst0 = nodeVar2;
		let nodeConst1 = min( min( nodeConst0.x, nodeConst0.y ), min( nodeConst0.z, nodeConst0.w ) );
		nodeVar0 = nodeConst1;
		let nodeConst2 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );

		if ( ( nodeConst0.w == nodeConst1 ) ) {

			nodeVar3 = vec2<f32>( 0.5, 0.5 );

		} else {


			if ( ( nodeConst0.z == nodeConst1 ) ) {

				nodeVar4 = vec2<f32>( 1.5, 0.5 );

			} else {


				if ( ( nodeConst0.y == nodeConst1 ) ) {

					nodeVar5 = vec2<f32>( 1.5, 1.5 );

				} else {

					nodeVar5 = vec2<f32>( 0.5, 1.5 );

				}

				nodeVar4 = nodeVar5;

			}

			nodeVar3 = nodeVar4;

		}

		let nodeConst3 = nodeVar3;
		nodeVar1 = ( ( floor( ( ( nodeVarying0 * nodeConst2 ) - vec2<f32>( 0.5 ) ) ) + nodeConst3 ) / nodeConst2 );
		

	} else {

		nodeVar7 = textureDimensions( nodeUniform1, u32( 0 ) );
		nodeVar6 = textureLoad( nodeUniform1, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar7 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar7 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		nodeVar0 = nodeVar6;
		

	}


	if ( ( nodeVar0 >= 1.0 ) ) {

		discard;
		

	}

	let nodeConst4 = vec2<f32>( textureDimensions( nodeUniform1, 0 ) );
	let nodeConst5 = floor( ( nodeVarying0 * nodeConst4 ) );
	let nodeConst6 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVarying0.x, ( 1.0 - nodeVarying0.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar0 ), 1.0 ) );
	var nodeVar8 : vec3<f32> = ( nodeConst6.xyz / vec3<f32>( nodeConst6.w ) );
	let nodeConst7 = nodeVar8;
	nodeVar9 = textureSample( nodeUniform3, nodeUniform3_sampler, nodeVar1 );
	let nodeConst8 = normalize( ( ( nodeVar9 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) ).xyz );
	let nodeConst9 = ( 1.0 / object.nodeUniform4 );
	let nodeConst10 = normalize( ( - nodeConst7 ) );
	let nodeConst11 = ( nodeConst7 + ( nodeConst10 * vec3<f32>( ( abs( nodeConst7.z ) * 0.0005 ) ) ) );
	let nodeConst12 = ( object.nodeUniform5 * vec4<f32>( nodeConst7, 1.0 ) );
	nodeVar10 = 0.0;

	for ( var i : i32 = 0; i < 3; i ++ ) {

		let nodeConst13 = ( ( ( f32( i ) + object.nodeUniform6 ) / 3.0 ) * 3.141592653589793 );
		nodeVar12 = textureDimensions( nodeUniform7, u32( 0 ) );
		nodeVar11 = textureLoad( nodeUniform7, vec2<u32>( clamp( floor( tsl_coord_repeatS_repeatT_2d( ( vec2<f32>( nodeVarying0.x, ( 1.0 - nodeVarying0.y ) ) * ( object.nodeUniform8 / vec2<f32>( textureDimensions( nodeUniform7, 0 ) ) ) ) ) * vec2<f32>( nodeVar12 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar12 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		let nodeConst14 = normalize( vec3<f32>( ( ( nodeVar11.xyz * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ).xy, 0.0 ) );
		let nodeConst15 = ( mat3x3<f32>( nodeConst14, vec3<f32>( ( nodeConst14.y * -1.0 ), nodeConst14.x, 0.0 ), vec3<f32>( 0.0, 0.0, 1.0 ) ) * vec3<f32>( cos( nodeConst13 ), sin( nodeConst13 ), 0.0 ) );
		let nodeConst16 = ( ( object.nodeUniform5 * vec4<f32>( nodeConst15, 0.0 ) ) * vec4<f32>( object.nodeUniform4 ) );
		let nodeConst17 = normalize( cross( nodeConst15, nodeConst10 ) );
		let nodeConst18 = cross( nodeConst17, nodeConst10 );
		let nodeConst19 = ( nodeConst8 - ( nodeConst17 * vec3<f32>( dot( nodeConst8, nodeConst17 ) ) ) );
		let nodeConst20 = length( nodeConst19 );
		let nodeConst21 = ( nodeConst19 / vec3<f32>( max( nodeConst20, 0.0001 ) ) );
		let nodeConst22 = dot( nodeConst21, nodeConst18 );
		let nodeConst23 = clamp( dot( nodeConst21, nodeConst10 ), 0.0, 1.0 );

		if ( ( nodeConst22 >= 0.0 ) ) {

			nodeVar13 = 1.0;

		} else {

			nodeVar13 = -1.0;

		}

		let nodeConst24 = ( nodeVar13 * acos( nodeConst23 ) );
		let nodeConst25 = cross( nodeConst21, nodeConst17 );
		let nodeConst26 = dot( nodeConst10, nodeConst25 );
		nodeVar14 = vec2<f32>( nodeConst26, ( - nodeConst26 ) );

		for ( var j : i32 = 0; j < 6; j ++ ) {

			let nodeConst27 = ( ( f32( j ) + fract( ( fn33( ( fragCoord.xy + vec2<f32>( object.nodeUniform9 ) ) ) + fn0( ( nodeVarying0 + vec2<f32>( ( object.nodeUniform6 * 0.02 ) ) ) ) ) ) ) * 0.16666666666666666 );
			let nodeConst28 = ( nodeConst16 * vec4<f32>( ( nodeConst27 * nodeConst27 ) ) );
			let nodeConst29 = fn31( ( nodeConst12 + nodeConst28 ) );
			nodeVar7 = textureDimensions( nodeUniform1, u32( 0 ) );
			nodeVar15 = textureLoad( nodeUniform1, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst29 ) * vec2<f32>( nodeVar7 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar7 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst30 = nodeVar15;
			let nodeConst31 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst29.x, ( 1.0 - nodeConst29.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst30 ), 1.0 ) );
			let nodeConst32 = ( nodeConst31.xyz / vec3<f32>( nodeConst31.w ) );
			let nodeConst33 = ( nodeConst32 - nodeConst11 );
			let nodeConst34 = length( nodeConst33 );

			if ( ( fn143( nodeConst29, nodeConst5, nodeConst4 ) && ( abs( nodeConst33.z ) < object.nodeUniform10 ) ) ) {

				let nodeConst35 = min( ( nodeConst34 * nodeConst9 ), 1.0 );
				nodeVar14.x = mix( max( nodeVar14.x, ( dot( nodeConst10, nodeConst33 ) / max( nodeConst34, 0.0001 ) ) ), nodeVar14.x, ( nodeConst35 * nodeConst35 ) );
				

			}

			let nodeConst36 = fn31( ( nodeConst12 - nodeConst28 ) );
			nodeVar16 = textureLoad( nodeUniform1, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst36 ) * vec2<f32>( nodeVar7 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar7 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
			let nodeConst37 = nodeVar16;
			let nodeConst38 = ( object.nodeUniform2 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst36.x, ( 1.0 - nodeConst36.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeConst37 ), 1.0 ) );
			let nodeConst39 = ( nodeConst38.xyz / vec3<f32>( nodeConst38.w ) );
			let nodeConst40 = ( nodeConst39 - nodeConst11 );
			let nodeConst41 = length( nodeConst40 );

			if ( ( fn143( nodeConst36, nodeConst5, nodeConst4 ) && ( abs( nodeConst40.z ) < object.nodeUniform10 ) ) ) {

				let nodeConst42 = min( ( nodeConst41 * nodeConst9 ), 1.0 );
				nodeVar14.y = mix( max( nodeVar14.y, ( dot( nodeConst10, nodeConst40 ) / max( nodeConst41, 0.0001 ) ) ), nodeVar14.y, ( nodeConst42 * nodeConst42 ) );
				

			}


		}

		let nodeConst43 = acos( clamp( nodeVar14.y, -1.0, 1.0 ) );
		let nodeConst44 = ( - acos( clamp( nodeVar14.x, -1.0, 1.0 ) ) );
		nodeVar10 = ( nodeVar10 + ( nodeConst20 * ( ( ( ( ( - cos( ( ( nodeConst43 * 2.0 ) - nodeConst24 ) ) ) + nodeConst23 ) + ( ( nodeConst43 * 2.0 ) * nodeConst22 ) ) + ( ( ( - cos( ( ( nodeConst44 * 2.0 ) - nodeConst24 ) ) ) + nodeConst23 ) + ( ( nodeConst44 * 2.0 ) * nodeConst22 ) ) ) * 0.25 ) ) );

	}

	nodeVar10 = clamp( ( nodeVar10 / 3.0 ), 0.0, 1.0 );
	nodeVar10 = pow( nodeVar10, object.nodeUniform11 );

	// result

	output.color = nodeVar10;

	return output;

}
