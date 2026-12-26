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


// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;

// codes
fn fn10 ( normal : vec3<f32> ) -> mat3x3<f32> {

	var nodeVar0 : f32;


	if ( ( normal.z >= 0.0 ) ) {

		nodeVar0 = 1.0;

	} else {

		nodeVar0 = -1.0;

	}

	let nodeConst0 = nodeVar0;
	let nodeConst1 = ( -1.0 / ( nodeConst0 + normal.z ) );
	let nodeConst2 = ( ( normal.x * normal.y ) * nodeConst1 );
	let nodeConst3 = vec3<f32>( ( ( ( ( normal.x * normal.x ) * nodeConst1 ) * nodeConst0 ) + 1.0 ), ( nodeConst2 * nodeConst0 ), ( - ( normal.x * nodeConst0 ) ) );
	let nodeConst4 = vec3<f32>( nodeConst2, ( ( ( normal.y * normal.y ) * nodeConst1 ) + nodeConst0 ), ( - normal.y ) );

	return mat3x3<f32>( nodeConst3, nodeConst4, normal );

}


fn fn142 ( V : vec3<f32>, ax : f32, ay : f32, r1 : f32, r2 : f32 ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : vec3<f32>;
	var nodeVar11 : vec3<f32>;
	var nodeVar12 : vec3<f32>;

	nodeVar0 = normalize( vec3<f32>( ( ax * V.x ), ( ay * V.y ), V.z ) );
	nodeVar1 = min( ax, ay );
	nodeVar2 = ( 1.0 + length( V.xy ) );
	nodeVar3 = ( nodeVar1 * nodeVar1 );
	nodeVar4 = ( nodeVar2 * nodeVar2 );
	nodeVar5 = ( ( ( 1.0 - nodeVar3 ) * nodeVar4 ) / ( nodeVar4 + ( ( nodeVar3 * V.z ) * V.z ) ) );
	nodeVar6 = ( nodeVar0.z * nodeVar5 );
	nodeVar7 = ( 6.283185307179586 * r1 );
	nodeVar8 = ( ( ( 1.0 - r2 ) * ( 1.0 + nodeVar6 ) ) - nodeVar6 );
	nodeVar9 = sqrt( max( 0.0, ( 1.0 - ( nodeVar8 * nodeVar8 ) ) ) );
	nodeVar10 = vec3<f32>( ( nodeVar9 * cos( nodeVar7 ) ), ( nodeVar9 * sin( nodeVar7 ) ), nodeVar8 );
	nodeVar11 = ( nodeVar10 + nodeVar0 );
	nodeVar12 = normalize( vec3<f32>( ( ax * nodeVar11.x ), ( ay * nodeVar11.y ), max( 0.0, nodeVar11.z ) ) );

	return nodeVar12;

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = max( ( nodeVarying0.x * nodeVarying0.x ), 0.001 );
	let nodeConst0 = normalize( vec3<f32>( ( nodeVarying0 - vec2<f32>( 0.5 ) ), 1.0 ) );
	let nodeConst1 = fn10( nodeConst0 );
	let nodeConst2 = normalize( vec3<f32>( ( nodeVarying0.yx - vec2<f32>( 0.5 ) ), 1.0 ) );
	nodeVar1 = vec3<f32>( dot( nodeConst1[ 0u ], nodeConst2 ), dot( nodeConst1[ 1u ], nodeConst2 ), dot( nodeConst0, nodeConst2 ) );
	let nodeConst3 = vec4<f32>( nodeVarying0, nodeVarying0.yx );
	nodeVar2 = fn142( nodeVar1, nodeVar0, nodeVar0, nodeConst3.x, nodeConst3.y );

	if ( ( nodeVar2.z < 0.0 ) ) {

		nodeVar2 = ( - nodeVar2 );
		

	}


	// result

	output.color = vec4<f32>( normalize( reflect( ( - nodeConst2 ), normalize( ( ( ( nodeConst1[ 0u ] * vec3<f32>( nodeVar2.x ) ) + ( nodeConst1[ 1u ] * vec3<f32>( nodeVar2.y ) ) ) + ( nodeConst0 * vec3<f32>( nodeVar2.z ) ) ) ) ) ), 1.0 );

	return output;

}
