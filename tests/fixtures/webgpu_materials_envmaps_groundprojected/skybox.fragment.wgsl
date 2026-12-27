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
@binding( 0 ) @group( 1 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform0 : texture_cube<f32>;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : f32
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = normalize( ( v_positionWorld - render.cameraPosition ) );
	nodeVar0 = render.cameraPosition;
	nodeVar0.y = ( nodeVar0.y - 15.0 );
	let nodeConst1 = dot( nodeVar0, nodeConst0 );
	let nodeConst2 = ( dot( nodeVar0, nodeVar0 ) - ( 100.0 * 100.0 ) );
	let nodeConst3 = ( ( nodeConst1 * nodeConst1 ) - nodeConst2 );
	nodeVar1 = vec3<f32>( 0.0, 1.0, 0.0 );

	if ( ( nodeConst3 >= 0.0 ) ) {

		nodeVar2 = ( sqrt( nodeConst3 ) - nodeConst1 );

	} else {

		nodeVar2 = -1.0;

	}


	if ( ( nodeVar2 > 0.0 ) ) {

		let nodeConst4 = vec3<f32>( 0.0, ( - 15.0 ), 0.0 );
		const nodeConst5 = vec3<f32>( 0.0, 1.0, 0.0 );
		let nodeConst6 = dot( nodeConst0, nodeConst5 );
		nodeVar3 = 1000000.0;

		if ( ( nodeConst6 <= 0.0 ) ) {

			let nodeConst7 = ( nodeVar0 - nodeConst4 );
			let nodeConst8 = ( ( - dot( nodeConst5, nodeConst7 ) ) / nodeConst6 );
			let nodeConst9 = ( nodeConst7 + ( nodeConst0 * vec3<f32>( nodeConst8 ) ) );

			if ( ( dot( nodeConst9, nodeConst9 ) < ( 100.0 * 100.0 ) ) ) {

				nodeVar3 = nodeConst8;
				

			}

			

		}

		nodeVar1 = ( ( nodeVar0 + ( nodeConst0 * vec3<f32>( min( nodeVar2, nodeVar3 ) ) ) ) / vec3<f32>( 100.0 ) );
		

	}

	nodeVar4 = textureSample( nodeUniform0, nodeUniform0_sampler, vec3<f32>( ( - nodeVar1.x ), nodeVar1.yz ) );
	DiffuseColor = nodeVar4;
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform3 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
