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
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;

// codes


@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, nodeVarying0 ).x;
	nodeVar1 = vec4<f32>( ( nodeVar0 * 0.171834215288643 ) );
	let nodeConst0 = ( ( vec2<f32>( 1.0, 1.0 ) * vec2<f32>( 1.0, 0.0 ) ) * object.nodeUniform1 );
	nodeVar2 = ( nodeConst0 * vec2<f32>( 1.4315548513058078 ) );
	nodeVar3 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar2 ) ).x;
	nodeVar4 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar2 ) ).x;
	nodeVar1 = ( nodeVar1 + vec4<f32>( ( ( nodeVar3 + nodeVar4 ) * 0.2757635697934845 ) ) );
	nodeVar5 = ( nodeConst0 * vec2<f32>( 3.3446009642287344 ) );
	nodeVar6 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar5 ) ).x;
	nodeVar7 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar5 ) ).x;
	nodeVar1 = ( nodeVar1 + vec4<f32>( ( ( nodeVar6 + nodeVar7 ) * 0.1147218552926702 ) ) );
	nodeVar8 = ( nodeConst0 * vec2<f32>( 5.266939913556408 ) );
	nodeVar9 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 + nodeVar8 ) ).x;
	nodeVar10 = textureSample( nodeUniform0, nodeUniform0_sampler, ( nodeVarying0 - nodeVar8 ) ).x;
	nodeVar1 = ( nodeVar1 + vec4<f32>( ( ( nodeVar9 + nodeVar10 ) * 0.023597467269523827 ) ) );

	// result

	output.color = nodeVar1;

	return output;

}
