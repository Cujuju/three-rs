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

struct objectStruct {
	nodeUniform1 : vec2<f32>
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec2<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec2<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec2<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : vec2<f32>;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : vec2<f32>;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : vec4<f32>;
var<private> nodeVar38 : vec2<f32>;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : vec2<f32>;
var<private> nodeVar42 : vec4<f32>;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : vec2<f32>;
var<private> nodeVar45 : vec4<f32>;
var<private> nodeVar46 : vec4<f32>;
var<private> nodeVar47 : vec2<f32>;
var<private> nodeVar48 : vec4<f32>;
var<private> nodeVar49 : vec4<f32>;
var<private> nodeVar50 : vec2<f32>;
var<private> nodeVar51 : vec4<f32>;
var<private> nodeVar52 : vec4<f32>;
var<private> nodeVar53 : vec2<f32>;
var<private> nodeVar54 : vec4<f32>;
var<private> nodeVar55 : vec4<f32>;
var<private> nodeVar56 : vec2<f32>;
var<private> nodeVar57 : vec4<f32>;
var<private> nodeVar58 : vec4<f32>;
var<private> nodeVar59 : vec2<f32>;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec2<f32>;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, nodeVarying0 );
	nodeVar1 = ( nodeVar0 * vec4<f32>( 0.027917486897724192 ) );
	let nodeConst0 = ( ( vec2<f32>( 1.0, 1.0 ) * vec2<f32>( 1.0, 0.0 ) ) * object.nodeUniform1 );
	nodeVar2 = ( nodeConst0 * vec2<f32>( 1.4981746971297139 ) );
	nodeVar3 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar2 ) );
	nodeVar4 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar2 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar3 + nodeVar4 ) * vec4<f32>( 0.05549665436103683 ) ) );
	nodeVar5 = ( nodeConst0 * vec2<f32>( 3.495741044056298 ) );
	nodeVar6 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar5 ) );
	nodeVar7 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar5 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar6 + nodeVar7 ) * vec4<f32>( 0.0541639128791686 ) ) );
	nodeVar8 = ( nodeConst0 * vec2<f32>( 5.493307592775824 ) );
	nodeVar9 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar8 ) );
	nodeVar10 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar8 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar9 + nodeVar10 ) * vec4<f32>( 0.05184511494452393 ) ) );
	nodeVar11 = ( nodeConst0 * vec2<f32>( 7.49087445855347 ) );
	nodeVar12 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar11 ) );
	nodeVar13 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar11 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar12 + nodeVar13 ) * vec4<f32>( 0.048669875311454544 ) ) );
	nodeVar14 = ( nodeConst0 * vec2<f32>( 9.48844175659434 ) );
	nodeVar15 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar14 ) );
	nodeVar16 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar14 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar15 + nodeVar16 ) * vec4<f32>( 0.04480920152511235 ) ) );
	nodeVar17 = ( nodeConst0 * vec2<f32>( 11.486009602021655 ) );
	nodeVar18 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar17 ) );
	nodeVar19 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar17 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar18 + nodeVar19 ) * vec4<f32>( 0.04046026790100024 ) ) );
	nodeVar20 = ( nodeConst0 * vec2<f32>( 13.483578109854967 ) );
	nodeVar21 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar20 ) );
	nodeVar22 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar20 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar21 + nodeVar22 ) * vec4<f32>( 0.035829840752457334 ) ) );
	nodeVar23 = ( nodeConst0 * vec2<f32>( 15.481147394988435 ) );
	nodeVar24 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar23 ) );
	nodeVar25 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar23 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar24 + nodeVar25 ) * vec4<f32>( 0.031118279243408646 ) ) );
	nodeVar26 = ( nodeConst0 * vec2<f32>( 17.478717572169128 ) );
	nodeVar27 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar26 ) );
	nodeVar28 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar26 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar27 + nodeVar28 ) * vec4<f32>( 0.026505795184260487 ) ) );
	nodeVar29 = ( nodeConst0 * vec2<f32>( 19.47628875597541 ) );
	nodeVar30 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar29 ) );
	nodeVar31 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar29 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar30 + nodeVar31 ) * vec4<f32>( 0.02214219474648862 ) ) );
	nodeVar32 = ( nodeConst0 * vec2<f32>( 21.47386106079538 ) );
	nodeVar33 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar32 ) );
	nodeVar34 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar32 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar33 + nodeVar34 ) * vec4<f32>( 0.018140742319975322 ) ) );
	nodeVar35 = ( nodeConst0 * vec2<f32>( 23.47143460080538 ) );
	nodeVar36 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar35 ) );
	nodeVar37 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar35 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar36 + nodeVar37 ) * vec4<f32>( 0.014576189223586111 ) ) );
	nodeVar38 = ( nodeConst0 * vec2<f32>( 25.469009489948608 ) );
	nodeVar39 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar38 ) );
	nodeVar40 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar38 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar39 + nodeVar40 ) * vec4<f32>( 0.011486493999296533 ) ) );
	nodeVar41 = ( nodeConst0 * vec2<f32>( 27.46658584191382 ) );
	nodeVar42 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar41 ) );
	nodeVar43 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar41 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar42 + nodeVar43 ) * vec4<f32>( 0.008877394626263045 ) ) );
	nodeVar44 = ( nodeConst0 * vec2<f32>( 29.464163770114105 ) );
	nodeVar45 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar44 ) );
	nodeVar46 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar44 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar45 + nodeVar46 ) * vec4<f32>( 0.006728807420917042 ) ) );
	nodeVar47 = ( nodeConst0 * vec2<f32>( 31.461743387665823 ) );
	nodeVar48 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar47 ) );
	nodeVar49 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar47 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar48 + nodeVar49 ) * vec4<f32>( 0.005002017444631798 ) ) );
	nodeVar50 = ( nodeConst0 * vec2<f32>( 33.45932480736761 ) );
	nodeVar51 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar50 ) );
	nodeVar52 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar50 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar51 + nodeVar52 ) * vec4<f32>( 0.003646757021461788 ) ) );
	nodeVar53 = ( nodeConst0 * vec2<f32>( 35.45690814167954 ) );
	nodeVar54 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar53 ) );
	nodeVar55 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar53 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar54 + nodeVar55 ) * vec4<f32>( 0.0026074919030799866 ) ) );
	nodeVar56 = ( nodeConst0 * vec2<f32>( 37.45449350270242 ) );
	nodeVar57 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar56 ) );
	nodeVar58 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar56 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar57 + nodeVar58 ) * vec4<f32>( 0.001828494320633396 ) ) );
	nodeVar59 = ( nodeConst0 * vec2<f32>( 39.45208100215719 ) );
	nodeVar60 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar59 ) );
	nodeVar61 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar59 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar60 + nodeVar61 ) * vec4<f32>( 0.001257531176220102 ) ) );
	nodeVar62 = ( nodeConst0 * vec2<f32>( 41.44967075136456 ) );
	nodeVar63 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar62 ) );
	nodeVar64 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar62 ) );
	nodeVar1 = ( nodeVar1 + ( ( nodeVar63 + nodeVar64 ) * vec4<f32>( 0.0008482002461613953 ) ) );

	// result

	output.color = nodeVar1;

	return output;

}
