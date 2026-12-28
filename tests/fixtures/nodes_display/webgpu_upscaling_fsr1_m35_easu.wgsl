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

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec4<f32>;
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
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : f32;

// codes


@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( ( nodeVarying0 * vec2<f32>( textureDimensions( nodeUniform0, 0 ) ) ) - vec2<f32>( 0.5 ) );
	let nodeConst1 = floor( nodeConst0 );
	let nodeConst2 = fract( nodeConst0 );
	let nodeConst3 = vec2<i32>( i32( nodeConst1.x ), i32( nodeConst1.y ) );
	nodeVar0 = vec2<f32>( 0.0, 0.0 );
	nodeVar1 = 0.0;
	let nodeConst4 = ( ( 1.0 - nodeConst2.x ) * ( 1.0 - nodeConst2.y ) );
	let nodeConst5 = ( nodeConst2.x * ( 1.0 - nodeConst2.y ) );
	let nodeConst6 = ( ( 1.0 - nodeConst2.x ) * nodeConst2.y );
	let nodeConst7 = ( nodeConst2.x * nodeConst2.y );
	nodeVar2 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 1, 0 ) ), u32( 0u ) );
	let nodeConst8 = nodeVar2;
	let nodeConst9 = ( ( ( nodeConst8.x * 0.5 ) + nodeConst8.y ) + ( nodeConst8.z * 0.5 ) );
	nodeVar3 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 0, 0 ) ), u32( 0u ) );
	let nodeConst10 = nodeVar3;
	let nodeConst11 = ( ( ( nodeConst10.x * 0.5 ) + nodeConst10.y ) + ( nodeConst10.z * 0.5 ) );
	let nodeConst12 = ( nodeConst9 - nodeConst11 );
	nodeVar4 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( -1, 0 ) ), u32( 0u ) );
	let nodeConst13 = nodeVar4;
	let nodeConst14 = ( ( ( nodeConst13.x * 0.5 ) + nodeConst13.y ) + ( nodeConst13.z * 0.5 ) );
	let nodeConst15 = ( nodeConst11 - nodeConst14 );
	let nodeConst16 = ( nodeConst9 - nodeConst14 );
	let nodeConst17 = max( abs( nodeConst12 ), abs( nodeConst15 ) );
	let nodeConst18 = clamp( ( abs( nodeConst16 ) / max( nodeConst17, 0.0000152587890625 ) ), 0.0, 1.0 );
	nodeVar0.x = ( nodeVar0.x + ( nodeConst16 * nodeConst4 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeConst18 * nodeConst18 ) * nodeConst4 ) );
	nodeVar5 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 0, 1 ) ), u32( 0u ) );
	let nodeConst19 = nodeVar5;
	let nodeConst20 = ( ( ( nodeConst19.x * 0.5 ) + nodeConst19.y ) + ( nodeConst19.z * 0.5 ) );
	let nodeConst21 = ( nodeConst20 - nodeConst11 );
	nodeVar6 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 0, -1 ) ), u32( 0u ) );
	let nodeConst22 = nodeVar6;
	let nodeConst23 = ( ( ( nodeConst22.x * 0.5 ) + nodeConst22.y ) + ( nodeConst22.z * 0.5 ) );
	let nodeConst24 = ( nodeConst11 - nodeConst23 );
	let nodeConst25 = ( nodeConst20 - nodeConst23 );
	let nodeConst26 = max( abs( nodeConst21 ), abs( nodeConst24 ) );
	let nodeConst27 = clamp( ( abs( nodeConst25 ) / max( nodeConst26, 0.0000152587890625 ) ), 0.0, 1.0 );
	nodeVar0.y = ( nodeVar0.y + ( nodeConst25 * nodeConst4 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeConst27 * nodeConst27 ) * nodeConst4 ) );
	nodeVar7 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 2, 0 ) ), u32( 0u ) );
	let nodeConst28 = nodeVar7;
	let nodeConst29 = ( ( ( nodeConst28.x * 0.5 ) + nodeConst28.y ) + ( nodeConst28.z * 0.5 ) );
	let nodeConst30 = ( nodeConst29 - nodeConst9 );
	let nodeConst31 = ( nodeConst9 - nodeConst11 );
	let nodeConst32 = ( nodeConst29 - nodeConst11 );
	let nodeConst33 = max( abs( nodeConst30 ), abs( nodeConst31 ) );
	let nodeConst34 = clamp( ( abs( nodeConst32 ) / max( nodeConst33, 0.0000152587890625 ) ), 0.0, 1.0 );
	nodeVar0.x = ( nodeVar0.x + ( nodeConst32 * nodeConst5 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeConst34 * nodeConst34 ) * nodeConst5 ) );
	nodeVar8 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 1, 1 ) ), u32( 0u ) );
	let nodeConst35 = nodeVar8;
	let nodeConst36 = ( ( ( nodeConst35.x * 0.5 ) + nodeConst35.y ) + ( nodeConst35.z * 0.5 ) );
	let nodeConst37 = ( nodeConst36 - nodeConst9 );
	nodeVar9 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 1, -1 ) ), u32( 0u ) );
	let nodeConst38 = nodeVar9;
	let nodeConst39 = ( ( ( nodeConst38.x * 0.5 ) + nodeConst38.y ) + ( nodeConst38.z * 0.5 ) );
	let nodeConst40 = ( nodeConst9 - nodeConst39 );
	let nodeConst41 = ( nodeConst36 - nodeConst39 );
	let nodeConst42 = max( abs( nodeConst37 ), abs( nodeConst40 ) );
	let nodeConst43 = clamp( ( abs( nodeConst41 ) / max( nodeConst42, 0.0000152587890625 ) ), 0.0, 1.0 );
	nodeVar0.y = ( nodeVar0.y + ( nodeConst41 * nodeConst5 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeConst43 * nodeConst43 ) * nodeConst5 ) );
	let nodeConst44 = ( nodeConst36 - nodeConst20 );
	nodeVar10 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( -1, 1 ) ), u32( 0u ) );
	let nodeConst45 = nodeVar10;
	let nodeConst46 = ( ( ( nodeConst45.x * 0.5 ) + nodeConst45.y ) + ( nodeConst45.z * 0.5 ) );
	let nodeConst47 = ( nodeConst20 - nodeConst46 );
	let nodeConst48 = ( nodeConst36 - nodeConst46 );
	let nodeConst49 = max( abs( nodeConst44 ), abs( nodeConst47 ) );
	let nodeConst50 = clamp( ( abs( nodeConst48 ) / max( nodeConst49, 0.0000152587890625 ) ), 0.0, 1.0 );
	nodeVar0.x = ( nodeVar0.x + ( nodeConst48 * nodeConst6 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeConst50 * nodeConst50 ) * nodeConst6 ) );
	nodeVar11 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 0, 2 ) ), u32( 0u ) );
	let nodeConst51 = nodeVar11;
	let nodeConst52 = ( ( ( nodeConst51.x * 0.5 ) + nodeConst51.y ) + ( nodeConst51.z * 0.5 ) );
	let nodeConst53 = ( nodeConst52 - nodeConst20 );
	let nodeConst54 = ( nodeConst20 - nodeConst11 );
	let nodeConst55 = ( nodeConst52 - nodeConst11 );
	let nodeConst56 = max( abs( nodeConst53 ), abs( nodeConst54 ) );
	let nodeConst57 = clamp( ( abs( nodeConst55 ) / max( nodeConst56, 0.0000152587890625 ) ), 0.0, 1.0 );
	nodeVar0.y = ( nodeVar0.y + ( nodeConst55 * nodeConst6 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeConst57 * nodeConst57 ) * nodeConst6 ) );
	nodeVar12 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 2, 1 ) ), u32( 0u ) );
	let nodeConst58 = nodeVar12;
	let nodeConst59 = ( ( ( nodeConst58.x * 0.5 ) + nodeConst58.y ) + ( nodeConst58.z * 0.5 ) );
	let nodeConst60 = ( nodeConst59 - nodeConst36 );
	let nodeConst61 = ( nodeConst36 - nodeConst20 );
	let nodeConst62 = ( nodeConst59 - nodeConst20 );
	let nodeConst63 = max( abs( nodeConst60 ), abs( nodeConst61 ) );
	let nodeConst64 = clamp( ( abs( nodeConst62 ) / max( nodeConst63, 0.0000152587890625 ) ), 0.0, 1.0 );
	nodeVar0.x = ( nodeVar0.x + ( nodeConst62 * nodeConst7 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeConst64 * nodeConst64 ) * nodeConst7 ) );
	nodeVar13 = textureLoad( nodeUniform0, ( nodeConst3 + vec2<i32>( 1, 2 ) ), u32( 0u ) );
	let nodeConst65 = nodeVar13;
	let nodeConst66 = ( ( ( nodeConst65.x * 0.5 ) + nodeConst65.y ) + ( nodeConst65.z * 0.5 ) );
	let nodeConst67 = ( nodeConst66 - nodeConst36 );
	let nodeConst68 = ( nodeConst36 - nodeConst9 );
	let nodeConst69 = ( nodeConst66 - nodeConst9 );
	let nodeConst70 = max( abs( nodeConst67 ), abs( nodeConst68 ) );
	let nodeConst71 = clamp( ( abs( nodeConst69 ) / max( nodeConst70, 0.0000152587890625 ) ), 0.0, 1.0 );
	nodeVar0.y = ( nodeVar0.y + ( nodeConst69 * nodeConst7 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeConst71 * nodeConst71 ) * nodeConst7 ) );
	let nodeConst72 = ( ( nodeVar0.x * nodeVar0.x ) + ( nodeVar0.y * nodeVar0.y ) );
	let nodeConst73 = ( nodeConst72 < 0.000030517578125 );
	let nodeConst74 = ( 1.0 / sqrt( max( nodeConst72, 0.000030517578125 ) ) );

	if ( nodeConst73 ) {

		nodeVar14 = 1.0;

	} else {

		nodeVar14 = nodeVar0.x;

	}

	nodeVar0.x = nodeVar14;

	if ( nodeConst73 ) {

		nodeVar15 = 1.0;

	} else {

		nodeVar15 = nodeConst74;

	}

	nodeVar0 = ( nodeVar0 * vec2<f32>( nodeVar15 ) );
	nodeVar1 = ( nodeVar1 * 0.5 );
	nodeVar1 = ( nodeVar1 * nodeVar1 );
	let nodeConst75 = ( ( ( nodeVar0.x * nodeVar0.x ) + ( nodeVar0.y * nodeVar0.y ) ) / max( abs( nodeVar0.x ), abs( nodeVar0.y ) ) );
	let nodeConst76 = vec2<f32>( ( 1.0 + ( ( nodeConst75 - 1.0 ) * nodeVar1 ) ), ( 1.0 - ( nodeVar1 * 0.5 ) ) );
	let nodeConst77 = ( 0.5 + ( -0.29000000000000004 * nodeVar1 ) );
	let nodeConst78 = ( 1.0 / nodeConst77 );
	nodeVar16 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar17 = 0.0;
	let nodeConst79 = ( vec2<f32>( 0.0, -1.0 ) - nodeConst2 );
	let nodeConst80 = ( ( nodeConst79.x * nodeVar0.x ) + ( nodeConst79.y * nodeVar0.y ) );
	let nodeConst81 = ( ( - ( nodeConst79.x * nodeVar0.y ) ) + ( nodeConst79.y * nodeVar0.x ) );
	let nodeConst82 = ( nodeConst80 * nodeConst76.x );
	let nodeConst83 = ( nodeConst81 * nodeConst76.y );
	let nodeConst84 = min( ( ( nodeConst82 * nodeConst82 ) + ( nodeConst83 * nodeConst83 ) ), nodeConst78 );
	let nodeConst85 = ( ( nodeConst84 * 0.4 ) - 1.0 );
	let nodeConst86 = ( ( nodeConst84 * nodeConst77 ) - 1.0 );
	let nodeConst87 = ( ( ( ( nodeConst85 * nodeConst85 ) * 1.5625 ) - 0.5625 ) * ( nodeConst86 * nodeConst86 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst22 * vec4<f32>( nodeConst87 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst87 );
	let nodeConst88 = ( vec2<f32>( 1.0, -1.0 ) - nodeConst2 );
	let nodeConst89 = ( ( nodeConst88.x * nodeVar0.x ) + ( nodeConst88.y * nodeVar0.y ) );
	let nodeConst90 = ( ( - ( nodeConst88.x * nodeVar0.y ) ) + ( nodeConst88.y * nodeVar0.x ) );
	let nodeConst91 = ( nodeConst89 * nodeConst76.x );
	let nodeConst92 = ( nodeConst90 * nodeConst76.y );
	let nodeConst93 = min( ( ( nodeConst91 * nodeConst91 ) + ( nodeConst92 * nodeConst92 ) ), nodeConst78 );
	let nodeConst94 = ( ( nodeConst93 * 0.4 ) - 1.0 );
	let nodeConst95 = ( ( nodeConst93 * nodeConst77 ) - 1.0 );
	let nodeConst96 = ( ( ( ( nodeConst94 * nodeConst94 ) * 1.5625 ) - 0.5625 ) * ( nodeConst95 * nodeConst95 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst38 * vec4<f32>( nodeConst96 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst96 );
	let nodeConst97 = ( vec2<f32>( -1.0, 0.0 ) - nodeConst2 );
	let nodeConst98 = ( ( nodeConst97.x * nodeVar0.x ) + ( nodeConst97.y * nodeVar0.y ) );
	let nodeConst99 = ( ( - ( nodeConst97.x * nodeVar0.y ) ) + ( nodeConst97.y * nodeVar0.x ) );
	let nodeConst100 = ( nodeConst98 * nodeConst76.x );
	let nodeConst101 = ( nodeConst99 * nodeConst76.y );
	let nodeConst102 = min( ( ( nodeConst100 * nodeConst100 ) + ( nodeConst101 * nodeConst101 ) ), nodeConst78 );
	let nodeConst103 = ( ( nodeConst102 * 0.4 ) - 1.0 );
	let nodeConst104 = ( ( nodeConst102 * nodeConst77 ) - 1.0 );
	let nodeConst105 = ( ( ( ( nodeConst103 * nodeConst103 ) * 1.5625 ) - 0.5625 ) * ( nodeConst104 * nodeConst104 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst13 * vec4<f32>( nodeConst105 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst105 );
	let nodeConst106 = ( vec2<f32>( 0.0, 0.0 ) - nodeConst2 );
	let nodeConst107 = ( ( nodeConst106.x * nodeVar0.x ) + ( nodeConst106.y * nodeVar0.y ) );
	let nodeConst108 = ( ( - ( nodeConst106.x * nodeVar0.y ) ) + ( nodeConst106.y * nodeVar0.x ) );
	let nodeConst109 = ( nodeConst107 * nodeConst76.x );
	let nodeConst110 = ( nodeConst108 * nodeConst76.y );
	let nodeConst111 = min( ( ( nodeConst109 * nodeConst109 ) + ( nodeConst110 * nodeConst110 ) ), nodeConst78 );
	let nodeConst112 = ( ( nodeConst111 * 0.4 ) - 1.0 );
	let nodeConst113 = ( ( nodeConst111 * nodeConst77 ) - 1.0 );
	let nodeConst114 = ( ( ( ( nodeConst112 * nodeConst112 ) * 1.5625 ) - 0.5625 ) * ( nodeConst113 * nodeConst113 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst10 * vec4<f32>( nodeConst114 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst114 );
	let nodeConst115 = ( vec2<f32>( 1.0, 0.0 ) - nodeConst2 );
	let nodeConst116 = ( ( nodeConst115.x * nodeVar0.x ) + ( nodeConst115.y * nodeVar0.y ) );
	let nodeConst117 = ( ( - ( nodeConst115.x * nodeVar0.y ) ) + ( nodeConst115.y * nodeVar0.x ) );
	let nodeConst118 = ( nodeConst116 * nodeConst76.x );
	let nodeConst119 = ( nodeConst117 * nodeConst76.y );
	let nodeConst120 = min( ( ( nodeConst118 * nodeConst118 ) + ( nodeConst119 * nodeConst119 ) ), nodeConst78 );
	let nodeConst121 = ( ( nodeConst120 * 0.4 ) - 1.0 );
	let nodeConst122 = ( ( nodeConst120 * nodeConst77 ) - 1.0 );
	let nodeConst123 = ( ( ( ( nodeConst121 * nodeConst121 ) * 1.5625 ) - 0.5625 ) * ( nodeConst122 * nodeConst122 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst8 * vec4<f32>( nodeConst123 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst123 );
	let nodeConst124 = ( vec2<f32>( 2.0, 0.0 ) - nodeConst2 );
	let nodeConst125 = ( ( nodeConst124.x * nodeVar0.x ) + ( nodeConst124.y * nodeVar0.y ) );
	let nodeConst126 = ( ( - ( nodeConst124.x * nodeVar0.y ) ) + ( nodeConst124.y * nodeVar0.x ) );
	let nodeConst127 = ( nodeConst125 * nodeConst76.x );
	let nodeConst128 = ( nodeConst126 * nodeConst76.y );
	let nodeConst129 = min( ( ( nodeConst127 * nodeConst127 ) + ( nodeConst128 * nodeConst128 ) ), nodeConst78 );
	let nodeConst130 = ( ( nodeConst129 * 0.4 ) - 1.0 );
	let nodeConst131 = ( ( nodeConst129 * nodeConst77 ) - 1.0 );
	let nodeConst132 = ( ( ( ( nodeConst130 * nodeConst130 ) * 1.5625 ) - 0.5625 ) * ( nodeConst131 * nodeConst131 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst28 * vec4<f32>( nodeConst132 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst132 );
	let nodeConst133 = ( vec2<f32>( -1.0, 1.0 ) - nodeConst2 );
	let nodeConst134 = ( ( nodeConst133.x * nodeVar0.x ) + ( nodeConst133.y * nodeVar0.y ) );
	let nodeConst135 = ( ( - ( nodeConst133.x * nodeVar0.y ) ) + ( nodeConst133.y * nodeVar0.x ) );
	let nodeConst136 = ( nodeConst134 * nodeConst76.x );
	let nodeConst137 = ( nodeConst135 * nodeConst76.y );
	let nodeConst138 = min( ( ( nodeConst136 * nodeConst136 ) + ( nodeConst137 * nodeConst137 ) ), nodeConst78 );
	let nodeConst139 = ( ( nodeConst138 * 0.4 ) - 1.0 );
	let nodeConst140 = ( ( nodeConst138 * nodeConst77 ) - 1.0 );
	let nodeConst141 = ( ( ( ( nodeConst139 * nodeConst139 ) * 1.5625 ) - 0.5625 ) * ( nodeConst140 * nodeConst140 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst45 * vec4<f32>( nodeConst141 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst141 );
	let nodeConst142 = ( vec2<f32>( 0.0, 1.0 ) - nodeConst2 );
	let nodeConst143 = ( ( nodeConst142.x * nodeVar0.x ) + ( nodeConst142.y * nodeVar0.y ) );
	let nodeConst144 = ( ( - ( nodeConst142.x * nodeVar0.y ) ) + ( nodeConst142.y * nodeVar0.x ) );
	let nodeConst145 = ( nodeConst143 * nodeConst76.x );
	let nodeConst146 = ( nodeConst144 * nodeConst76.y );
	let nodeConst147 = min( ( ( nodeConst145 * nodeConst145 ) + ( nodeConst146 * nodeConst146 ) ), nodeConst78 );
	let nodeConst148 = ( ( nodeConst147 * 0.4 ) - 1.0 );
	let nodeConst149 = ( ( nodeConst147 * nodeConst77 ) - 1.0 );
	let nodeConst150 = ( ( ( ( nodeConst148 * nodeConst148 ) * 1.5625 ) - 0.5625 ) * ( nodeConst149 * nodeConst149 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst19 * vec4<f32>( nodeConst150 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst150 );
	let nodeConst151 = ( vec2<f32>( 1.0, 1.0 ) - nodeConst2 );
	let nodeConst152 = ( ( nodeConst151.x * nodeVar0.x ) + ( nodeConst151.y * nodeVar0.y ) );
	let nodeConst153 = ( ( - ( nodeConst151.x * nodeVar0.y ) ) + ( nodeConst151.y * nodeVar0.x ) );
	let nodeConst154 = ( nodeConst152 * nodeConst76.x );
	let nodeConst155 = ( nodeConst153 * nodeConst76.y );
	let nodeConst156 = min( ( ( nodeConst154 * nodeConst154 ) + ( nodeConst155 * nodeConst155 ) ), nodeConst78 );
	let nodeConst157 = ( ( nodeConst156 * 0.4 ) - 1.0 );
	let nodeConst158 = ( ( nodeConst156 * nodeConst77 ) - 1.0 );
	let nodeConst159 = ( ( ( ( nodeConst157 * nodeConst157 ) * 1.5625 ) - 0.5625 ) * ( nodeConst158 * nodeConst158 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst35 * vec4<f32>( nodeConst159 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst159 );
	let nodeConst160 = ( vec2<f32>( 2.0, 1.0 ) - nodeConst2 );
	let nodeConst161 = ( ( nodeConst160.x * nodeVar0.x ) + ( nodeConst160.y * nodeVar0.y ) );
	let nodeConst162 = ( ( - ( nodeConst160.x * nodeVar0.y ) ) + ( nodeConst160.y * nodeVar0.x ) );
	let nodeConst163 = ( nodeConst161 * nodeConst76.x );
	let nodeConst164 = ( nodeConst162 * nodeConst76.y );
	let nodeConst165 = min( ( ( nodeConst163 * nodeConst163 ) + ( nodeConst164 * nodeConst164 ) ), nodeConst78 );
	let nodeConst166 = ( ( nodeConst165 * 0.4 ) - 1.0 );
	let nodeConst167 = ( ( nodeConst165 * nodeConst77 ) - 1.0 );
	let nodeConst168 = ( ( ( ( nodeConst166 * nodeConst166 ) * 1.5625 ) - 0.5625 ) * ( nodeConst167 * nodeConst167 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst58 * vec4<f32>( nodeConst168 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst168 );
	let nodeConst169 = ( vec2<f32>( 0.0, 2.0 ) - nodeConst2 );
	let nodeConst170 = ( ( nodeConst169.x * nodeVar0.x ) + ( nodeConst169.y * nodeVar0.y ) );
	let nodeConst171 = ( ( - ( nodeConst169.x * nodeVar0.y ) ) + ( nodeConst169.y * nodeVar0.x ) );
	let nodeConst172 = ( nodeConst170 * nodeConst76.x );
	let nodeConst173 = ( nodeConst171 * nodeConst76.y );
	let nodeConst174 = min( ( ( nodeConst172 * nodeConst172 ) + ( nodeConst173 * nodeConst173 ) ), nodeConst78 );
	let nodeConst175 = ( ( nodeConst174 * 0.4 ) - 1.0 );
	let nodeConst176 = ( ( nodeConst174 * nodeConst77 ) - 1.0 );
	let nodeConst177 = ( ( ( ( nodeConst175 * nodeConst175 ) * 1.5625 ) - 0.5625 ) * ( nodeConst176 * nodeConst176 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst51 * vec4<f32>( nodeConst177 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst177 );
	let nodeConst178 = ( vec2<f32>( 1.0, 2.0 ) - nodeConst2 );
	let nodeConst179 = ( ( nodeConst178.x * nodeVar0.x ) + ( nodeConst178.y * nodeVar0.y ) );
	let nodeConst180 = ( ( - ( nodeConst178.x * nodeVar0.y ) ) + ( nodeConst178.y * nodeVar0.x ) );
	let nodeConst181 = ( nodeConst179 * nodeConst76.x );
	let nodeConst182 = ( nodeConst180 * nodeConst76.y );
	let nodeConst183 = min( ( ( nodeConst181 * nodeConst181 ) + ( nodeConst182 * nodeConst182 ) ), nodeConst78 );
	let nodeConst184 = ( ( nodeConst183 * 0.4 ) - 1.0 );
	let nodeConst185 = ( ( nodeConst183 * nodeConst77 ) - 1.0 );
	let nodeConst186 = ( ( ( ( nodeConst184 * nodeConst184 ) * 1.5625 ) - 0.5625 ) * ( nodeConst185 * nodeConst185 ) );
	nodeVar16 = ( nodeVar16 + ( nodeConst65 * vec4<f32>( nodeConst186 ) ) );
	nodeVar17 = ( nodeVar17 + nodeConst186 );
	nodeVar16 = ( nodeVar16 / vec4<f32>( nodeVar17 ) );
	let nodeConst187 = min( min( nodeConst10, nodeConst8 ), min( nodeConst19, nodeConst35 ) );
	let nodeConst188 = max( max( nodeConst10, nodeConst8 ), max( nodeConst19, nodeConst35 ) );

	// result

	output.color = clamp( nodeVar16, nodeConst187, nodeConst188 );

	return output;

}
