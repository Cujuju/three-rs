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
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;
@binding( 1 ) @group( 0 ) var nodeUniform1 : texture_2d<f32>;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : vec4<f32>;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : vec4<f32>;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : vec4<f32>;
var<private> nodeVar42 : vec4<f32>;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : vec4<f32>;
var<private> nodeVar46 : vec4<f32>;
var<private> nodeVar47 : vec4<f32>;
var<private> nodeVar48 : vec4<f32>;
var<private> nodeVar49 : vec4<f32>;
var<private> nodeVar50 : vec4<f32>;
var<private> nodeVar51 : vec4<f32>;
var<private> nodeVar52 : vec4<f32>;
var<private> nodeVar53 : vec4<f32>;
var<private> nodeVar54 : vec4<f32>;
var<private> nodeVar55 : vec4<f32>;
var<private> nodeVar56 : vec4<f32>;
var<private> nodeVar57 : vec4<f32>;
var<private> nodeVar58 : vec4<f32>;
var<private> nodeVar59 : vec4<f32>;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec4<f32>;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : vec4<f32>;
var<private> nodeVar65 : vec4<f32>;
var<private> nodeVar66 : vec4<f32>;
var<private> nodeVar67 : vec4<f32>;
var<private> nodeVar68 : vec4<f32>;
var<private> nodeVar69 : vec4<f32>;
var<private> nodeVar70 : vec4<f32>;
var<private> nodeVar71 : vec4<f32>;
var<private> nodeVar72 : vec4<f32>;
var<private> nodeVar73 : vec4<f32>;
var<private> nodeVar74 : vec4<f32>;
var<private> nodeVar75 : vec4<f32>;
var<private> nodeVar76 : vec4<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = floor( fragCoord.xy );
	nodeVar0 = textureLoad( nodeUniform0, vec2<i32>( nodeConst0 ), u32( 0u ) );
	nodeVar1 = textureLoad( nodeUniform1, vec2<i32>( nodeConst0 ), u32( 0u ) );
	nodeVar2 = ( nodeVar0 / vec4<f32>( max( nodeVar1.w, 0.0001 ) ) );

	if ( ( nodeVar1.w < 0.02 ) ) {

		nodeVar3 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
		nodeVar4 = 0.0;

		if ( ( nodeVar4 == 0.0 ) ) {

			let nodeConst1 = ( floor( ( nodeConst0 / vec2<f32>( 128.0, 244.0 ) ) ) * vec2<f32>( 128.0, 244.0 ) );
			let nodeConst2 = ( ( nodeConst1 + vec2<f32>( 128.0, 244.0 ) ) - vec2<f32>( 1.0 ) );
			let nodeConst3 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -1.0, -1.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar5 = textureLoad( nodeUniform0, nodeConst3, u32( 0u ) );
			nodeVar6 = textureLoad( nodeUniform1, nodeConst3, u32( 0u ) );
			let nodeConst4 = step( 0.02, nodeVar6.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar5 / vec4<f32>( max( nodeVar6.w, 0.0001 ) ) ) * vec4<f32>( nodeConst4 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst4 );
			let nodeConst5 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, -1.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar7 = textureLoad( nodeUniform0, nodeConst5, u32( 0u ) );
			nodeVar8 = textureLoad( nodeUniform1, nodeConst5, u32( 0u ) );
			let nodeConst6 = step( 0.02, nodeVar8.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar7 / vec4<f32>( max( nodeVar8.w, 0.0001 ) ) ) * vec4<f32>( nodeConst6 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst6 );
			let nodeConst7 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 1.0, -1.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar9 = textureLoad( nodeUniform0, nodeConst7, u32( 0u ) );
			nodeVar10 = textureLoad( nodeUniform1, nodeConst7, u32( 0u ) );
			let nodeConst8 = step( 0.02, nodeVar10.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar9 / vec4<f32>( max( nodeVar10.w, 0.0001 ) ) ) * vec4<f32>( nodeConst8 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst8 );
			let nodeConst9 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -1.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar11 = textureLoad( nodeUniform0, nodeConst9, u32( 0u ) );
			nodeVar12 = textureLoad( nodeUniform1, nodeConst9, u32( 0u ) );
			let nodeConst10 = step( 0.02, nodeVar12.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar11 / vec4<f32>( max( nodeVar12.w, 0.0001 ) ) ) * vec4<f32>( nodeConst10 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst10 );
			let nodeConst11 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar13 = textureLoad( nodeUniform0, nodeConst11, u32( 0u ) );
			nodeVar14 = textureLoad( nodeUniform1, nodeConst11, u32( 0u ) );
			let nodeConst12 = step( 0.02, nodeVar14.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar13 / vec4<f32>( max( nodeVar14.w, 0.0001 ) ) ) * vec4<f32>( nodeConst12 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst12 );
			let nodeConst13 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 1.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar15 = textureLoad( nodeUniform0, nodeConst13, u32( 0u ) );
			nodeVar16 = textureLoad( nodeUniform1, nodeConst13, u32( 0u ) );
			let nodeConst14 = step( 0.02, nodeVar16.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar15 / vec4<f32>( max( nodeVar16.w, 0.0001 ) ) ) * vec4<f32>( nodeConst14 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst14 );
			let nodeConst15 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -1.0, 1.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar17 = textureLoad( nodeUniform0, nodeConst15, u32( 0u ) );
			nodeVar18 = textureLoad( nodeUniform1, nodeConst15, u32( 0u ) );
			let nodeConst16 = step( 0.02, nodeVar18.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar17 / vec4<f32>( max( nodeVar18.w, 0.0001 ) ) ) * vec4<f32>( nodeConst16 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst16 );
			let nodeConst17 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, 1.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar19 = textureLoad( nodeUniform0, nodeConst17, u32( 0u ) );
			nodeVar20 = textureLoad( nodeUniform1, nodeConst17, u32( 0u ) );
			let nodeConst18 = step( 0.02, nodeVar20.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar19 / vec4<f32>( max( nodeVar20.w, 0.0001 ) ) ) * vec4<f32>( nodeConst18 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst18 );
			let nodeConst19 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 1.0, 1.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar21 = textureLoad( nodeUniform0, nodeConst19, u32( 0u ) );
			nodeVar22 = textureLoad( nodeUniform1, nodeConst19, u32( 0u ) );
			let nodeConst20 = step( 0.02, nodeVar22.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar21 / vec4<f32>( max( nodeVar22.w, 0.0001 ) ) ) * vec4<f32>( nodeConst20 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst20 );
			

		}


		if ( ( nodeVar4 == 0.0 ) ) {

			let nodeConst1 = ( floor( ( nodeConst0 / vec2<f32>( 128.0, 244.0 ) ) ) * vec2<f32>( 128.0, 244.0 ) );
			let nodeConst2 = ( ( nodeConst1 + vec2<f32>( 128.0, 244.0 ) ) - vec2<f32>( 1.0 ) );
			let nodeConst21 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -2.0, -2.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar23 = textureLoad( nodeUniform0, nodeConst21, u32( 0u ) );
			nodeVar24 = textureLoad( nodeUniform1, nodeConst21, u32( 0u ) );
			let nodeConst22 = step( 0.02, nodeVar24.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar23 / vec4<f32>( max( nodeVar24.w, 0.0001 ) ) ) * vec4<f32>( nodeConst22 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst22 );
			let nodeConst23 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, -2.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar25 = textureLoad( nodeUniform0, nodeConst23, u32( 0u ) );
			nodeVar26 = textureLoad( nodeUniform1, nodeConst23, u32( 0u ) );
			let nodeConst24 = step( 0.02, nodeVar26.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar25 / vec4<f32>( max( nodeVar26.w, 0.0001 ) ) ) * vec4<f32>( nodeConst24 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst24 );
			let nodeConst25 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 2.0, -2.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar27 = textureLoad( nodeUniform0, nodeConst25, u32( 0u ) );
			nodeVar28 = textureLoad( nodeUniform1, nodeConst25, u32( 0u ) );
			let nodeConst26 = step( 0.02, nodeVar28.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar27 / vec4<f32>( max( nodeVar28.w, 0.0001 ) ) ) * vec4<f32>( nodeConst26 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst26 );
			let nodeConst27 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -2.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar29 = textureLoad( nodeUniform0, nodeConst27, u32( 0u ) );
			nodeVar30 = textureLoad( nodeUniform1, nodeConst27, u32( 0u ) );
			let nodeConst28 = step( 0.02, nodeVar30.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar29 / vec4<f32>( max( nodeVar30.w, 0.0001 ) ) ) * vec4<f32>( nodeConst28 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst28 );
			let nodeConst29 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar31 = textureLoad( nodeUniform0, nodeConst29, u32( 0u ) );
			nodeVar32 = textureLoad( nodeUniform1, nodeConst29, u32( 0u ) );
			let nodeConst30 = step( 0.02, nodeVar32.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar31 / vec4<f32>( max( nodeVar32.w, 0.0001 ) ) ) * vec4<f32>( nodeConst30 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst30 );
			let nodeConst31 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 2.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar33 = textureLoad( nodeUniform0, nodeConst31, u32( 0u ) );
			nodeVar34 = textureLoad( nodeUniform1, nodeConst31, u32( 0u ) );
			let nodeConst32 = step( 0.02, nodeVar34.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar33 / vec4<f32>( max( nodeVar34.w, 0.0001 ) ) ) * vec4<f32>( nodeConst32 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst32 );
			let nodeConst33 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -2.0, 2.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar35 = textureLoad( nodeUniform0, nodeConst33, u32( 0u ) );
			nodeVar36 = textureLoad( nodeUniform1, nodeConst33, u32( 0u ) );
			let nodeConst34 = step( 0.02, nodeVar36.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar35 / vec4<f32>( max( nodeVar36.w, 0.0001 ) ) ) * vec4<f32>( nodeConst34 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst34 );
			let nodeConst35 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, 2.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar37 = textureLoad( nodeUniform0, nodeConst35, u32( 0u ) );
			nodeVar38 = textureLoad( nodeUniform1, nodeConst35, u32( 0u ) );
			let nodeConst36 = step( 0.02, nodeVar38.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar37 / vec4<f32>( max( nodeVar38.w, 0.0001 ) ) ) * vec4<f32>( nodeConst36 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst36 );
			let nodeConst37 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 2.0, 2.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar39 = textureLoad( nodeUniform0, nodeConst37, u32( 0u ) );
			nodeVar40 = textureLoad( nodeUniform1, nodeConst37, u32( 0u ) );
			let nodeConst38 = step( 0.02, nodeVar40.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar39 / vec4<f32>( max( nodeVar40.w, 0.0001 ) ) ) * vec4<f32>( nodeConst38 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst38 );
			

		}


		if ( ( nodeVar4 == 0.0 ) ) {

			let nodeConst1 = ( floor( ( nodeConst0 / vec2<f32>( 128.0, 244.0 ) ) ) * vec2<f32>( 128.0, 244.0 ) );
			let nodeConst2 = ( ( nodeConst1 + vec2<f32>( 128.0, 244.0 ) ) - vec2<f32>( 1.0 ) );
			let nodeConst39 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -4.0, -4.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar41 = textureLoad( nodeUniform0, nodeConst39, u32( 0u ) );
			nodeVar42 = textureLoad( nodeUniform1, nodeConst39, u32( 0u ) );
			let nodeConst40 = step( 0.02, nodeVar42.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar41 / vec4<f32>( max( nodeVar42.w, 0.0001 ) ) ) * vec4<f32>( nodeConst40 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst40 );
			let nodeConst41 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, -4.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar43 = textureLoad( nodeUniform0, nodeConst41, u32( 0u ) );
			nodeVar44 = textureLoad( nodeUniform1, nodeConst41, u32( 0u ) );
			let nodeConst42 = step( 0.02, nodeVar44.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar43 / vec4<f32>( max( nodeVar44.w, 0.0001 ) ) ) * vec4<f32>( nodeConst42 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst42 );
			let nodeConst43 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 4.0, -4.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar45 = textureLoad( nodeUniform0, nodeConst43, u32( 0u ) );
			nodeVar46 = textureLoad( nodeUniform1, nodeConst43, u32( 0u ) );
			let nodeConst44 = step( 0.02, nodeVar46.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar45 / vec4<f32>( max( nodeVar46.w, 0.0001 ) ) ) * vec4<f32>( nodeConst44 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst44 );
			let nodeConst45 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -4.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar47 = textureLoad( nodeUniform0, nodeConst45, u32( 0u ) );
			nodeVar48 = textureLoad( nodeUniform1, nodeConst45, u32( 0u ) );
			let nodeConst46 = step( 0.02, nodeVar48.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar47 / vec4<f32>( max( nodeVar48.w, 0.0001 ) ) ) * vec4<f32>( nodeConst46 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst46 );
			let nodeConst47 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar49 = textureLoad( nodeUniform0, nodeConst47, u32( 0u ) );
			nodeVar50 = textureLoad( nodeUniform1, nodeConst47, u32( 0u ) );
			let nodeConst48 = step( 0.02, nodeVar50.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar49 / vec4<f32>( max( nodeVar50.w, 0.0001 ) ) ) * vec4<f32>( nodeConst48 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst48 );
			let nodeConst49 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 4.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar51 = textureLoad( nodeUniform0, nodeConst49, u32( 0u ) );
			nodeVar52 = textureLoad( nodeUniform1, nodeConst49, u32( 0u ) );
			let nodeConst50 = step( 0.02, nodeVar52.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar51 / vec4<f32>( max( nodeVar52.w, 0.0001 ) ) ) * vec4<f32>( nodeConst50 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst50 );
			let nodeConst51 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -4.0, 4.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar53 = textureLoad( nodeUniform0, nodeConst51, u32( 0u ) );
			nodeVar54 = textureLoad( nodeUniform1, nodeConst51, u32( 0u ) );
			let nodeConst52 = step( 0.02, nodeVar54.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar53 / vec4<f32>( max( nodeVar54.w, 0.0001 ) ) ) * vec4<f32>( nodeConst52 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst52 );
			let nodeConst53 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, 4.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar55 = textureLoad( nodeUniform0, nodeConst53, u32( 0u ) );
			nodeVar56 = textureLoad( nodeUniform1, nodeConst53, u32( 0u ) );
			let nodeConst54 = step( 0.02, nodeVar56.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar55 / vec4<f32>( max( nodeVar56.w, 0.0001 ) ) ) * vec4<f32>( nodeConst54 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst54 );
			let nodeConst55 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 4.0, 4.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar57 = textureLoad( nodeUniform0, nodeConst55, u32( 0u ) );
			nodeVar58 = textureLoad( nodeUniform1, nodeConst55, u32( 0u ) );
			let nodeConst56 = step( 0.02, nodeVar58.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar57 / vec4<f32>( max( nodeVar58.w, 0.0001 ) ) ) * vec4<f32>( nodeConst56 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst56 );
			

		}


		if ( ( nodeVar4 == 0.0 ) ) {

			let nodeConst1 = ( floor( ( nodeConst0 / vec2<f32>( 128.0, 244.0 ) ) ) * vec2<f32>( 128.0, 244.0 ) );
			let nodeConst2 = ( ( nodeConst1 + vec2<f32>( 128.0, 244.0 ) ) - vec2<f32>( 1.0 ) );
			let nodeConst57 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -8.0, -8.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar59 = textureLoad( nodeUniform0, nodeConst57, u32( 0u ) );
			nodeVar60 = textureLoad( nodeUniform1, nodeConst57, u32( 0u ) );
			let nodeConst58 = step( 0.02, nodeVar60.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar59 / vec4<f32>( max( nodeVar60.w, 0.0001 ) ) ) * vec4<f32>( nodeConst58 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst58 );
			let nodeConst59 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, -8.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar61 = textureLoad( nodeUniform0, nodeConst59, u32( 0u ) );
			nodeVar62 = textureLoad( nodeUniform1, nodeConst59, u32( 0u ) );
			let nodeConst60 = step( 0.02, nodeVar62.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar61 / vec4<f32>( max( nodeVar62.w, 0.0001 ) ) ) * vec4<f32>( nodeConst60 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst60 );
			let nodeConst61 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 8.0, -8.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar63 = textureLoad( nodeUniform0, nodeConst61, u32( 0u ) );
			nodeVar64 = textureLoad( nodeUniform1, nodeConst61, u32( 0u ) );
			let nodeConst62 = step( 0.02, nodeVar64.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar63 / vec4<f32>( max( nodeVar64.w, 0.0001 ) ) ) * vec4<f32>( nodeConst62 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst62 );
			let nodeConst63 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -8.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar65 = textureLoad( nodeUniform0, nodeConst63, u32( 0u ) );
			nodeVar66 = textureLoad( nodeUniform1, nodeConst63, u32( 0u ) );
			let nodeConst64 = step( 0.02, nodeVar66.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar65 / vec4<f32>( max( nodeVar66.w, 0.0001 ) ) ) * vec4<f32>( nodeConst64 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst64 );
			let nodeConst65 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar67 = textureLoad( nodeUniform0, nodeConst65, u32( 0u ) );
			nodeVar68 = textureLoad( nodeUniform1, nodeConst65, u32( 0u ) );
			let nodeConst66 = step( 0.02, nodeVar68.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar67 / vec4<f32>( max( nodeVar68.w, 0.0001 ) ) ) * vec4<f32>( nodeConst66 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst66 );
			let nodeConst67 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 8.0, 0.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar69 = textureLoad( nodeUniform0, nodeConst67, u32( 0u ) );
			nodeVar70 = textureLoad( nodeUniform1, nodeConst67, u32( 0u ) );
			let nodeConst68 = step( 0.02, nodeVar70.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar69 / vec4<f32>( max( nodeVar70.w, 0.0001 ) ) ) * vec4<f32>( nodeConst68 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst68 );
			let nodeConst69 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( -8.0, 8.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar71 = textureLoad( nodeUniform0, nodeConst69, u32( 0u ) );
			nodeVar72 = textureLoad( nodeUniform1, nodeConst69, u32( 0u ) );
			let nodeConst70 = step( 0.02, nodeVar72.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar71 / vec4<f32>( max( nodeVar72.w, 0.0001 ) ) ) * vec4<f32>( nodeConst70 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst70 );
			let nodeConst71 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 0.0, 8.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar73 = textureLoad( nodeUniform0, nodeConst71, u32( 0u ) );
			nodeVar74 = textureLoad( nodeUniform1, nodeConst71, u32( 0u ) );
			let nodeConst72 = step( 0.02, nodeVar74.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar73 / vec4<f32>( max( nodeVar74.w, 0.0001 ) ) ) * vec4<f32>( nodeConst72 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst72 );
			let nodeConst73 = vec2<i32>( clamp( ( nodeConst0 + vec2<f32>( 8.0, 8.0 ) ), nodeConst1, nodeConst2 ) );
			nodeVar75 = textureLoad( nodeUniform0, nodeConst73, u32( 0u ) );
			nodeVar76 = textureLoad( nodeUniform1, nodeConst73, u32( 0u ) );
			let nodeConst74 = step( 0.02, nodeVar76.w );
			nodeVar3 = ( nodeVar3 + ( ( nodeVar75 / vec4<f32>( max( nodeVar76.w, 0.0001 ) ) ) * vec4<f32>( nodeConst74 ) ) );
			nodeVar4 = ( nodeVar4 + nodeConst74 );
			

		}

		nodeVar2 = ( nodeVar3 / vec4<f32>( max( nodeVar4, 1.0 ) ) );
		

	}


	// result

	output.color = nodeVar2;

	return output;

}
