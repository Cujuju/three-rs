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
@binding( 3 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;

struct objectStruct {
	nodeUniform2 : vec2<f32>
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : vec2<i32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec4<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = vec2<i32>( fragCoord.xy );
	nodeVar0 = textureLoad( nodeUniform0, nodeConst0, u32( 0u ) );
	nodeVar1 = nodeVar0;
	nodeVar2 = nodeVar1.xyz;
	nodeVar3 = textureLoad( nodeUniform1, nodeConst0, u32( 0u ) );
	nodeVar4 = nodeVar3.w;
	nodeVar5 = vec2<f32>( 0.0, 0.0 );

	for ( var y : i32 = -1; y <= 1; y ++ ) {

		for ( var x : i32 = -1; x <= 1; x ++ ) {

			nodeVar6 = clamp( ( nodeConst0 + vec2<i32>( x, y ) ), vec2<i32>( 0, 0 ), ( vec2<i32>( object.nodeUniform2 ) - vec2<i32>( i32( 1.0 ) ) ) );
			nodeVar7 = textureLoad( nodeUniform3, nodeVar6, u32( 0u ) );
			nodeVar8 = nodeVar7.x;
			nodeVar9 = textureLoad( nodeUniform1, nodeVar6, u32( 0u ) );

			if ( ( ( nodeVar8 >= 0.0 ) && ( nodeVar9.w == nodeVar4 ) ) ) {

				let nodeConst1 = ( ( 2.0 - abs( f32( x ) ) ) * ( 2.0 - abs( f32( y ) ) ) );
				nodeVar5 = ( nodeVar5 + vec2<f32>( ( nodeVar8 * nodeConst1 ), nodeConst1 ) );
				

			}


		}

	}

	nodeVar11 = textureLoad( nodeUniform3, nodeConst0, u32( 0u ) );

	if ( ( ( nodeVar11.x < 0.0 ) || ( nodeVar1.w <= 0.0 ) ) ) {

		nodeVar10 = -1.0;

	} else {

		nodeVar10 = sqrt( ( nodeVar5.x / max( nodeVar5.y, 0.000001 ) ) );

	}


	// result

	output.color = vec4<f32>( nodeVar2, nodeVar10 );

	return output;

}
