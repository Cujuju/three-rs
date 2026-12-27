// Three.js r188 - Node System

// directives


// structs


// uniforms
@binding( 3 ) @group( 0 ) var nodeUniform4 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat3x3<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform5 : vec2<f32>,
	nodeUniform6 : vec3<f32>
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying0 : vec2<f32>,
	@location( 1 ) vVisibility : f32,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar3 : vec2<f32>;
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

// codes


@vertex
fn main( @location( 0 ) uv : vec2<f32>,
	@location( 1 ) position : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	varyings.nodeVarying0 = uv;
	nodeVar3 = position.xy;
	nodeVar4 = textureLoad( nodeUniform4, vec2<i32>( 2, 2 ), u32( 0u ) );
	nodeVar5 = nodeVar4;
	nodeVar6 = textureLoad( nodeUniform4, vec2<i32>( 8, 2 ), u32( 0u ) );
	nodeVar5 = ( nodeVar5 + nodeVar6 );
	nodeVar7 = textureLoad( nodeUniform4, vec2<i32>( 14, 2 ), u32( 0u ) );
	nodeVar5 = ( nodeVar5 + nodeVar7 );
	nodeVar8 = textureLoad( nodeUniform4, vec2<i32>( 14, 8 ), u32( 0u ) );
	nodeVar5 = ( nodeVar5 + nodeVar8 );
	nodeVar9 = textureLoad( nodeUniform4, vec2<i32>( 14, 14 ), u32( 0u ) );
	nodeVar5 = ( nodeVar5 + nodeVar9 );
	nodeVar10 = textureLoad( nodeUniform4, vec2<i32>( 8, 14 ), u32( 0u ) );
	nodeVar5 = ( nodeVar5 + nodeVar10 );
	nodeVar11 = textureLoad( nodeUniform4, vec2<i32>( 2, 14 ), u32( 0u ) );
	nodeVar5 = ( nodeVar5 + nodeVar11 );
	nodeVar12 = textureLoad( nodeUniform4, vec2<i32>( 2, 8 ), u32( 0u ) );
	nodeVar5 = ( nodeVar5 + nodeVar12 );
	nodeVar13 = textureLoad( nodeUniform4, vec2<i32>( 8, 8 ), u32( 0u ) );
	nodeVar5 = ( nodeVar5 + nodeVar13 );
	varyings.vVisibility = ( nodeVar5.x / 9.0 );
	varyings.vVisibility = ( varyings.vVisibility * ( 1.0 - ( nodeVar5.y / 9.0 ) ) );
	varyings.vVisibility = ( varyings.vVisibility * ( nodeVar5.z / 9.0 ) );

	// result

	varyings.builtinClipSpace = vec4<f32>( ( ( nodeVar3 * object.nodeUniform5 ) + object.nodeUniform6.xy ), object.nodeUniform6.z, 1.0 );

	return varyings;

}
