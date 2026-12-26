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




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = vec4<f32>( ( fn10( normalize( vec3<f32>( nodeVarying3, 1.0 ) ) ) * vec3<f32>( nodeVarying3, 0.5 ) ), 1.0 );

	return output;

}
