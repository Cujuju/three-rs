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
fn fn45 ( color : vec4<f32>, slope : vec3<f32>, offset : vec3<f32>, power : vec3<f32>, saturation : f32, luminanceCoefficients : vec3<f32> ) -> vec4<f32> {

	

	var nodeVar0 : vec3<f32> = max( ( ( color.xyz * slope ) + offset ), vec3<f32>( 0.0 ) );

	if ( ( nodeVar0.x > 0.0 ) ) {

		let nodeConst0 = pow( nodeVar0, power );
		nodeVar0.x = nodeConst0.x;
		

	}


	if ( ( nodeVar0.y > 0.0 ) ) {

		let nodeConst0 = pow( nodeVar0, power );
		nodeVar0.y = nodeConst0.y;
		

	}


	if ( ( nodeVar0.z > 0.0 ) ) {

		let nodeConst0 = pow( nodeVar0, power );
		nodeVar0.z = nodeConst0.z;
		

	}

	let nodeConst1 = dot( color.xyz, luminanceCoefficients );
	nodeVar0 = max( ( vec3<f32>( nodeConst1 ) + ( ( nodeVar0 - vec3<f32>( nodeConst1 ) ) * vec3<f32>( saturation ) ) ), vec3<f32>( 0.0 ) );

	return vec4<f32>( nodeVar0, color.w );

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code


	// result

	output.color = ( fn45( vec4<f32>( nodeVarying3, 0.5, 1.0 ), vec3<f32>( 1.1, 1.0, 0.9 ), vec3<f32>( 0.1, 0.1, 0.1 ), vec3<f32>( 1.2, 1.2, 1.2 ), 0.9, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) + fn45( vec4<f32>( nodeVarying3.y, nodeVarying3.x, 0.25, 1.0 ), vec3<f32>( 1.0, 1.0, 1.0 ), vec3<f32>( 0.0, 0.0, 0.0 ), vec3<f32>( 1.0, 1.0, 1.0 ), 1.0, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) );

	return output;

}
