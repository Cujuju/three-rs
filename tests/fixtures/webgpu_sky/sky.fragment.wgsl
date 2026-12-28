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
@binding( 1 ) @group( 1 ) var nodeUniform21_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform21 : texture_2d<f32>;

struct renderStruct {
	nodeUniform19 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : vec3<f32>,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : u32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform20 : f32,
	nodeUniform22 : f32,
	nodeUniform23 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : bool;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : vec2<f32>;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : f32;

// codes
fn fn144 ( i : vec2<f32> ) -> f32 {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = fract( ( vec3<f32>( i, 0.0 ).xyx * vec3<f32>( 0.1031 ) ) );
	nodeVar0 = ( nodeVar0 + vec3<f32>( dot( nodeVar0, ( nodeVar0.yzx + vec3<f32>( 33.33 ) ) ) ) );

	return fract( ( ( nodeVar0.x + nodeVar0.y ) * nodeVar0.z ) );

}


fn fn145 ( p : vec2<f32> ) -> f32 {

	

	let nodeConst0 = floor( p );
	let nodeConst1 = fract( p );
	let nodeConst2 = ( ( nodeConst1 * nodeConst1 ) * ( vec2<f32>( 3.0 ) - ( nodeConst1 * vec2<f32>( 2.0 ) ) ) );

	return ( ( mix( mix( fn144( nodeConst0 ), fn144( ( nodeConst0 + vec2<f32>( 1.0, 0.0 ) ) ), nodeConst2.x ), mix( fn144( ( nodeConst0 + vec2<f32>( 0.0, 1.0 ) ) ), fn144( ( nodeConst0 + vec2<f32>( 1.0, 1.0 ) ) ), nodeConst2.x ), nodeConst2.y ) * 2.0 ) - 1.0 );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec3<f32>,
	@location( 1 ) nodeVarying1 : vec3<f32>,
	@location( 2 ) v_positionWorld : vec3<f32>,
	@location( 3 ) nodeVarying4 : vec3<f32>,
	@location( 4 ) nodeVarying5 : vec3<f32>,
	@location( 5 ) nodeVarying6 : vec3<f32>,
	@location( 6 ) nodeVarying7 : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst3 = normalize( ( v_positionWorld - render.cameraPosition ) );
	let nodeConst4 = dot( nodeConst3, nodeVarying4 );
	let nodeConst5 = ( ( ( nodeConst4 * smoothstep( -0.15, 0.0, nodeConst3.y ) ) * 0.5 ) + 0.5 );
	let nodeConst7 = clamp( ( vec3<f32>( object.nodeUniform10 ) + ( vec3<f32>( object.nodeUniform11 ) * vec3<f32>( -1.0, 0.0, 1.0 ) ) ), vec3<f32>( -0.99 ), vec3<f32>( 0.99 ) );
	let nodeConst8 = ( nodeConst7 * nodeConst7 );
	let nodeConst9 = inverseSqrt( max( vec3<f32>( 0.0001, 0.0001, 0.0001 ), ( ( vec3<f32>( 1.0 ) - ( ( vec3<f32>( 2.0 ) * nodeConst7 ) * vec3<f32>( nodeConst4 ) ) ) + nodeConst8 ) ) );
	let nodeConst10 = ( ( ( nodeVarying1 * vec3<f32>( ( 0.05968310365946075 * ( 1.0 + ( nodeConst5 * nodeConst5 ) ) ) ) ) + ( nodeVarying5 * ( ( ( vec3<f32>( 0.07957747154594767 ) * ( vec3<f32>( 1.0 ) - nodeConst8 ) ) * ( ( nodeConst9 * nodeConst9 ) * nodeConst9 ) ) * vec3<f32>( smoothstep( -0.06, 0.0, nodeConst3.y ) ) ) ) ) / ( nodeVarying1 + nodeVarying6 ) );
	let nodeConst11 = max( 0.0, nodeConst3.y );
	let nodeConst12 = ( 1.0 / ( nodeConst11 + ( 0.02739 / ( ( nodeConst11 * ( ( nodeConst11 * 26.0 ) + 18.6 ) ) + 1.0 ) ) ) );
	let nodeConst13 = ( 8400.0 * nodeConst12 );
	let nodeConst14 = ( 1250.0 * nodeConst12 );
	let nodeConst15 = exp( ( - ( ( nodeVarying1 * vec3<f32>( nodeConst13 ) ) + ( nodeVarying6 * vec3<f32>( nodeConst14 ) ) ) ) );
	let nodeConst16 = max( vec3<f32>( 0.0, 0.0, 0.0 ), ( ( nodeVarying0 * nodeConst10 ) * ( vec3<f32>( 1.0 ) - nodeConst15 ) ) );
	nodeVar0 = ( nodeConst16 * sqrt( nodeConst16 ) );
	let nodeConst17 = clamp( ( 1.0 - nodeVarying4.y ), 0.0, 1.0 );
	let nodeConst18 = ( nodeConst17 * nodeConst17 );
	nodeVar0 = ( nodeVar0 * mix( vec3<f32>( 1.0, 1.0, 1.0 ), sqrt( max( vec3<f32>( 0.0, 0.0, 0.0 ), ( ( nodeVarying0 * nodeConst10 ) * nodeConst15 ) ) ), ( ( nodeConst18 * nodeConst18 ) * nodeConst17 ) ) );
	nodeVar1 = ( ( nodeVar0 * vec3<f32>( 0.04 ) ) + vec3<f32>( 0.0, 0.0003, 0.00075 ) );
	let nodeConst19 = ( 0.009308389071322325 * object.nodeUniform12 );
	let nodeConst20 = clamp( ( 1.0 - ( ( ( 1.0 - nodeConst4 ) * 2.0 ) / ( nodeConst19 * nodeConst19 ) ) ), 0.0, 1.0 );
	nodeVar2 = bool( object.nodeUniform13 );
	nodeVar3 = ( ( nodeVar1 + ( ( vec3<f32>( 0.1, 0.1, 0.1 ) * nodeConst15 ) * vec3<f32>( 0.04 ) ) ) + ( ( min( ( nodeVarying0 * nodeConst15 ), vec3<f32>( 80.0 ) ) * vec3<f32>( 760.0 ) ) * ( ( ( vec3<f32>( smoothstep( 0.0, 0.1, nodeConst20 ) ) * ( vec3<f32>( 0.561, 0.479, 0.3568 ) + ( vec3<f32>( 0.6585, 0.7815, 0.9648 ) * vec3<f32>( sqrt( nodeConst20 ) ) ) ) ) * vec3<f32>( f32( nodeVar2 ) ) ) * vec3<f32>( smoothstep( -0.002, 0.002, nodeConst3.y ) ) ) ) );

	if ( ( ( nodeConst3.y > 0.0 ) && ( object.nodeUniform14 > 0.0 ) ) ) {

		let nodeConst21 = ( 2.0 / ( sqrt( ( ( nodeConst3.y * nodeConst3.y ) + 0.015 ) ) + nodeConst3.y ) );
		let nodeConst22 = ( nodeConst21 * 0.5 );
		let nodeConst23 = mix( 1.0, 0.1, object.nodeUniform18 );
		nodeVar4 = log2( ( ( ( ( ( ( object.nodeUniform15 * max( dot( nodeConst3, object.nodeUniform16 ), 0.05 ) ) * max( nodeConst22, ( ( nodeConst3.y * nodeConst22 ) + ( ( ( ( 1.0 - ( nodeConst3.y * nodeConst3.y ) ) * nodeConst22 ) * nodeConst22 ) * ( ( nodeConst3.y / sqrt( ( ( nodeConst3.y * nodeConst3.y ) + 0.015 ) ) ) + 1.0 ) ) ) ) ) * object.nodeUniform17 ) * 19200.0 ) / nodeConst23 ) + 1e-8 ) );
		let nodeConst24 = vec2<f32>( ( render.nodeUniform19 * object.nodeUniform20 ) );
		let nodeConst25 = ( ( ( nodeConst3.xz * vec2<f32>( ( nodeConst21 / nodeConst23 ) ) ) * vec2<f32>( object.nodeUniform17 ) ) + nodeConst24 );
		nodeVar5 = ( nodeConst25 * vec2<f32>( 600.0 ) );
		nodeVar6 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( nodeVar5 / vec2<f32>( 32.0 ) ), nodeVar4 ).x;
		nodeVar7 = ( nodeVar6 * 0.55 );
		let nodeConst26 = ( ( render.nodeUniform19 * object.nodeUniform20 ) * 200.0 );
		nodeVar5 = ( ( vec2<f32>( ( ( nodeVar5.x * 0.8 ) + ( nodeVar5.y * 0.6 ) ), ( ( nodeVar5.y * 0.8 ) - ( nodeVar5.x * 0.6 ) ) ) * vec2<f32>( 2.08 ) ) + vec2<f32>( nodeConst26 ) );
		nodeVar8 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( nodeVar5 / vec2<f32>( 32.0 ) ), ( nodeVar4 + 1.0566 ) ).x;
		nodeVar7 = ( ( ( nodeVar7 + ( nodeVar8 * 0.275 ) ) * 0.72 ) + 0.5 );
		let nodeConst27 = ( object.nodeUniform14 * ( 1.0 - object.nodeUniform14 ) );

		if ( ( ( nodeVar7 + 0.34 ) > ( 1.0 - min( 1.0, ( object.nodeUniform14 + ( nodeConst27 * 0.75 ) ) ) ) ) ) {

			nodeVar9 = object.nodeUniform14;

			if ( ( nodeConst27 > 0.005 ) ) {

				let nodeConst28 = ( 1.0 + ( mix( 0.45, 1.0, smoothstep( 0.02, 0.2, nodeConst3.y ) ) * 0.26 ) );
				let nodeConst29 = ( ( ( ( nodeConst3.xz * vec2<f32>( ( ( ( nodeConst28 * 2.0 ) / ( sqrt( ( ( nodeConst3.y * nodeConst3.y ) + ( 0.015 * nodeConst28 ) ) ) + nodeConst3.y ) ) / nodeConst23 ) ) ) * vec2<f32>( object.nodeUniform17 ) ) + nodeConst24 ) + ( vec2<f32>( 0.75, 0.3 ) * vec2<f32>( object.nodeUniform17 ) ) );
				nodeVar9 = clamp( ( object.nodeUniform14 + ( ( fn145( ( ( ( nodeConst25 + nodeConst29 ) * vec2<f32>( 75.0 ) ) + vec2<f32>( 2.1, 1.3 ) ) ) * nodeConst27 ) * 0.65 ) ), 0.0, 1.0 );
				

			}

			let nodeConst30 = ( 1.0 - nodeVar9 );

			if ( ( ( nodeVar9 > 0.005 ) && ( ( nodeVar7 + 0.34 ) > nodeConst30 ) ) ) {

				let nodeConst28 = ( 1.0 + ( mix( 0.45, 1.0, smoothstep( 0.02, 0.2, nodeConst3.y ) ) * 0.26 ) );
				let nodeConst29 = ( ( ( ( nodeConst3.xz * vec2<f32>( ( ( ( nodeConst28 * 2.0 ) / ( sqrt( ( ( nodeConst3.y * nodeConst3.y ) + ( 0.015 * nodeConst28 ) ) ) + nodeConst3.y ) ) / nodeConst23 ) ) ) * vec2<f32>( object.nodeUniform17 ) ) + nodeConst24 ) + ( vec2<f32>( 0.75, 0.3 ) * vec2<f32>( object.nodeUniform17 ) ) );
				nodeVar10 = ( nodeConst29 * vec2<f32>( 600.0 ) );
				nodeVar11 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( nodeVar10 / vec2<f32>( 32.0 ) ), nodeVar4 ).x;
				nodeVar12 = ( nodeVar11 * 0.55 );
				nodeVar10 = ( ( vec2<f32>( ( ( nodeVar10.x * 0.8 ) + ( nodeVar10.y * 0.6 ) ), ( ( nodeVar10.y * 0.8 ) - ( nodeVar10.x * 0.6 ) ) ) * vec2<f32>( 2.08 ) ) + vec2<f32>( nodeConst26 ) );
				nodeVar13 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( nodeVar10 / vec2<f32>( 32.0 ) ), ( nodeVar4 + 1.0566 ) ).x;
				nodeVar12 = ( ( ( nodeVar12 + ( nodeVar13 * 0.275 ) ) * 0.72 ) + 0.5 );

				if ( ( ( max( nodeVar7, nodeVar12 ) + 0.24 ) > nodeConst30 ) ) {

					let nodeConst31 = ( nodeVar12 - nodeVar7 );
					let nodeConst32 = mix( nodeVar5, nodeVar10, mix( clamp( ( 0.5 + ( ( nodeConst31 * 0.45 ) / ( abs( nodeConst31 ) + 0.12 ) ) ), 0.15, 0.82 ), 0.18, ( smoothstep( ( nodeConst30 - 0.12 ), ( nodeConst30 + 0.18 ), nodeVar7 ) * 0.8 ) ) );
					nodeVar14 = ( ( vec2<f32>( ( ( nodeConst32.x * 0.8 ) + ( nodeConst32.y * 0.6 ) ), ( ( nodeConst32.y * 0.8 ) - ( nodeConst32.x * 0.6 ) ) ) * vec2<f32>( 2.08 ) ) + vec2<f32>( nodeConst26 ) );
					nodeVar15 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( nodeVar14 / vec2<f32>( 32.0 ) ), ( nodeVar4 + 2.1132 ) ).x;
					nodeVar16 = nodeVar15;
					nodeVar14 = ( ( vec2<f32>( ( ( nodeVar14.x * 0.8 ) + ( nodeVar14.y * 0.6 ) ), ( ( nodeVar14.y * 0.8 ) - ( nodeVar14.x * 0.6 ) ) ) * vec2<f32>( 2.08 ) ) + vec2<f32>( nodeConst26 ) );
					nodeVar17 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( nodeVar14 / vec2<f32>( 32.0 ) ), ( nodeVar4 + 3.1698 ) ).x;
					nodeVar18 = nodeVar17;
					nodeVar19 = smoothstep( 0.025, 0.24, nodeConst3.y );
					nodeVar20 = 0.0;
					nodeVar21 = ( ( max( nodeVar7, nodeVar12 ) + ( nodeVar16 * 0.12 ) ) + ( ( nodeVar18 * 0.06 ) * nodeVar19 ) );

					if ( ( ( nodeVar19 > 0.01 ) && ( ( nodeVar21 + 0.1 ) > nodeConst30 ) ) ) {

						nodeVar14 = ( ( vec2<f32>( ( ( nodeVar14.x * 0.8 ) + ( nodeVar14.y * 0.6 ) ), ( ( nodeVar14.y * 0.8 ) - ( nodeVar14.x * 0.6 ) ) ) * vec2<f32>( 2.08 ) ) + vec2<f32>( nodeConst26 ) );
						nodeVar22 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( nodeVar14 / vec2<f32>( 32.0 ) ), ( nodeVar4 + 4.2264 ) ).x;
						nodeVar23 = nodeVar22;
						nodeVar24 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( ( ( vec2<f32>( ( ( nodeVar14.x * 0.8 ) + ( nodeVar14.y * 0.6 ) ), ( ( nodeVar14.y * 0.8 ) - ( nodeVar14.x * 0.6 ) ) ) * vec2<f32>( 2.15 ) ) - vec2<f32>( ( nodeConst26 * 0.7 ) ) ) / vec2<f32>( 32.0 ) ), ( nodeVar4 + 5.3307 ) ).x;
						nodeVar25 = nodeVar24;
						nodeVar20 = mix( ( ( ( nodeVar23 * 0.65 ) + ( nodeVar25 * 0.35 ) ) * 0.09 ), ( ( ( ( ( abs( nodeVar23 ) * 0.66 ) + ( abs( nodeVar25 ) * 0.34 ) ) - 0.46 ) * 1.45 ) * 0.16 ), smoothstep( ( nodeConst30 - 0.01 ), ( nodeConst30 + 0.15 ), nodeVar21 ) );
						

					}

					nodeVar26 = ( ( nodeVar16 * 0.12 ) + ( ( ( nodeVar18 * 0.06 ) + nodeVar20 ) * nodeVar19 ) );
					nodeVar27 = clamp( ( nodeVar7 + ( nodeVar26 * mix( 0.9, 0.6, clamp( nodeVar7, 0.0, 1.0 ) ) ) ), 0.0, 1.0 );
					nodeVar28 = clamp( ( nodeVar12 + ( nodeVar26 * mix( 1.2, 0.8, clamp( nodeVar12, 0.0, 1.0 ) ) ) ), 0.0, 1.0 );

					if ( ( max( nodeVar27, nodeVar28 ) > nodeConst30 ) ) {

						nodeVar29 = 1.0;
						nodeVar30 = 0.0;
						nodeVar31 = 0.0;
						nodeVar32 = 0.0;
						nodeVar33 = 0.0;

						for ( var i : i32 = 0; i < 4; i ++ ) {

							nodeVar34 = ( ( f32( i ) + 0.5 ) * 0.25 );
							nodeVar35 = mix( nodeVar27, nodeVar28, nodeVar34 );
							let nodeConst33 = max( 0.18, ( 0.88 - ( nodeConst30 * 0.88 ) ) );
							nodeVar36 = clamp( ( ( nodeVar35 - nodeConst30 ) / nodeConst33 ), 0.0, 1.0 );
							nodeVar37 = ( ( nodeVar36 * 2.25 ) / ( 1.0 + ( nodeVar36 * 1.25 ) ) );
							nodeVar38 = ( ( nodeVar36 * ( 0.45 + ( smoothstep( 0.0, 0.13, nodeVar34 ) * 0.75 ) ) ) * smoothstep( 0.0, 0.32, ( ( nodeVar37 - nodeVar34 ) + 0.07 ) ) );
							let nodeConst34 = ( ( object.nodeUniform22 * 5.5 ) * mix( 1.0, ( 1.0 / max( nodeConst3.y, 0.28 ) ), 0.55 ) );
							nodeVar39 = ( nodeVar38 * nodeConst34 );
							nodeVar40 = ( 1.0 / ( 1.0 + ( nodeVar39 + ( ( nodeVar39 * nodeVar39 ) * 0.5 ) ) ) );
							nodeVar41 = ( nodeVar29 * ( 1.0 - nodeVar40 ) );
							nodeVar31 = ( nodeVar31 + ( nodeVar41 * nodeVar34 ) );
							nodeVar32 = ( nodeVar32 + ( nodeVar41 * nodeVar37 ) );
							nodeVar33 = ( nodeVar33 + ( nodeVar41 * nodeVar35 ) );
							nodeVar29 = ( nodeVar29 * nodeVar40 );
							nodeVar30 = ( nodeVar30 + nodeVar38 );

						}

						let nodeConst34 = ( ( object.nodeUniform22 * 5.5 ) * mix( 1.0, ( 1.0 / max( nodeConst3.y, 0.28 ) ), 0.55 ) );
						let nodeConst35 = ( ( 1.0 - exp( ( - ( nodeVar30 * nodeConst34 ) ) ) ) * smoothstep( 0.0, ( 0.015 + ( 0.03 * object.nodeUniform18 ) ), nodeConst3.y ) );

						if ( ( nodeConst35 > 0.001 ) ) {

							let nodeConst36 = ( 1.0 / max( ( 1.0 - nodeVar29 ), 0.0001 ) );
							let nodeConst37 = ( nodeVar31 * nodeConst36 );
							nodeVar42 = ( ( mix( nodeConst25, nodeConst29, nodeConst37 ) + ( nodeVarying4.xz * vec2<f32>( ( ( ( mix( 0.95, 0.5, max( 0.0, nodeVarying4.y ) ) * ( 1.15 - ( nodeConst37 * 0.5 ) ) ) / nodeConst23 ) * object.nodeUniform17 ) ) ) ) * vec2<f32>( 600.0 ) );
							nodeVar43 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( nodeVar42 / vec2<f32>( 32.0 ) ), nodeVar4 ).x;
							nodeVar44 = ( nodeVar43 * 0.58 );
							nodeVar42 = ( ( vec2<f32>( ( ( nodeVar42.x * 0.8 ) + ( nodeVar42.y * 0.6 ) ), ( ( nodeVar42.y * 0.8 ) - ( nodeVar42.x * 0.6 ) ) ) * vec2<f32>( 2.08 ) ) + vec2<f32>( nodeConst26 ) );
							nodeVar45 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, ( nodeVar42 / vec2<f32>( 32.0 ) ), ( nodeVar4 + 1.0566 ) ).x;
							nodeVar44 = ( nodeVar44 + ( nodeVar45 * 0.32 ) );
							nodeVar46 = ( ( nodeVar44 * 0.72 ) + 0.5 );
							let nodeConst33 = max( 0.18, ( 0.88 - ( nodeConst30 * 0.88 ) ) );
							nodeVar47 = clamp( ( ( nodeVar46 - nodeConst30 ) / nodeConst33 ), 0.0, 1.0 );
							let nodeConst38 = max( vec3<f32>( 0.0, 0.0, 0.0 ), ( ( nodeVarying0 * ( ( ( nodeVarying1 * vec3<f32>( ( 0.05968310365946075 * 1.5 ) ) ) + ( nodeVarying5 * vec3<f32>( 0.07957747154594767 ) ) ) / ( nodeVarying1 + nodeVarying6 ) ) ) * ( vec3<f32>( 1.0 ) - nodeConst15 ) ) );
							let nodeConst39 = mix( 0.42, 0.2, object.nodeUniform22 );
							let nodeConst40 = max( 0.0, ( ( nodeVar32 * nodeConst36 ) - nodeConst37 ) );
							let nodeConst42 = ( ( object.nodeUniform22 * ( 0.7 + ( object.nodeUniform22 * 1.3 ) ) ) * ( ( ( ( max( 0.0, ( ( ( nodeVar47 * 2.25 ) / ( 1.0 + ( nodeVar47 * 1.25 ) ) ) - ( nodeConst37 + ( max( 0.0, nodeVarying4.y ) * 0.26 ) ) ) ) * 3.8 ) + ( max( 0.0, ( nodeVar46 - ( nodeVar33 * nodeConst36 ) ) ) * 6.0 ) ) + ( nodeConst40 * mix( 0.8, 3.0, max( 0.0, nodeVarying4.y ) ) ) ) + ( nodeVar47 * 0.8 ) ) );
							let nodeConst43 = inverseSqrt( ( 1.0625 + ( nodeConst4 * 0.5 ) ) );
							let nodeConst44 = inverseSqrt( ( 1.5184 - ( nodeConst4 * 1.44 ) ) );
							let nodeConst45 = mix( ( ( ( nodeConst43 * nodeConst43 ) * nodeConst43 ) * 0.9375 ), min( ( ( ( nodeConst44 * nodeConst44 ) * nodeConst44 ) * 0.4816 ), 4.5 ), 0.6 );
							let nodeConst46 = mix( 0.35, 0.08, object.nodeUniform18 );
							nodeVar3 = mix( nodeVar3, mix( nodeVar1, ( ( ( ( ( ( nodeConst38 * sqrt( nodeConst38 ) ) * vec3<f32>( 0.04 ) ) + vec3<f32>( 0.0, 0.0003, 0.00075 ) ) * vec3<f32>( ( nodeConst39 + ( ( ( 1.08 - nodeConst39 ) * exp( ( - ( nodeConst40 * ( 0.65 + ( object.nodeUniform22 * 1.65 ) ) ) ) ) ) * mix( 0.72, 1.0, nodeConst37 ) ) ) ) ) + ( ( ( nodeVarying0 * nodeVarying7 ) * vec3<f32>( mix( 0.011, 0.028, smoothstep( 0.0, 0.5, nodeVarying4.y ) ) ) ) * vec3<f32>( ( ( ( exp( ( - nodeConst42 ) ) * nodeConst45 ) * mix( ( 1.0 - ( exp( ( ( nodeVar30 * nodeConst34 ) * -1.3 ) ) * 0.36 ) ), 1.0, max( 0.0, nodeConst4 ) ) ) + ( ( 0.48 / ( ( nodeConst42 * 0.32 ) + 1.0 ) ) * mix( 1.0, min( nodeConst45, 1.3 ), 0.28 ) ) ) ) ) ) * vec3<f32>( max( smoothstep( -0.1, 0.02, nodeVarying4.y ), 0.03 ) ) ), exp( ( - dot( ( ( ( nodeVarying1 * vec3<f32>( nodeConst13 ) ) * vec3<f32>( nodeConst46 ) ) + ( ( nodeVarying6 * vec3<f32>( nodeConst14 ) ) * vec3<f32>( min( 1.0, ( nodeConst46 * 2.5 ) ) ) ) ), vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ) ), nodeConst35 );
							

						}

						

					}

					

				}

				

			}

			

		}

		

	}

	DiffuseColor = vec4<f32>( nodeVar3, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform23 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
