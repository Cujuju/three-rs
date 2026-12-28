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

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform10 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraWorldMatrix : mat4x4<f32>,
	cameraProjectionMatrixInverse : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraProjectionMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> alpha : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : vec3<f32>;

// codes
fn fn134 ( p1 : vec3<f32>, p2 : vec3<f32>, p3 : vec3<f32>, p4 : vec3<f32> ) -> vec2<f32> {

	

	let nodeConst0 = ( p1 - p3 );
	let nodeConst1 = ( p4 - p3 );
	let nodeConst2 = dot( nodeConst0, nodeConst1 );
	let nodeConst3 = ( p2 - p1 );
	let nodeConst4 = dot( nodeConst1, nodeConst3 );
	let nodeConst5 = dot( nodeConst1, nodeConst1 );
	let nodeConst6 = clamp( ( ( ( nodeConst2 * nodeConst4 ) - ( dot( nodeConst0, nodeConst3 ) * nodeConst5 ) ) / ( ( dot( nodeConst3, nodeConst3 ) * nodeConst5 ) - ( nodeConst4 * nodeConst4 ) ) ), 0.0, 1.0 );

	return vec2<f32>( nodeConst6, clamp( ( ( nodeConst2 + ( nodeConst4 * nodeConst6 ) ) / nodeConst5 ), 0.0, 1.0 ) );

}




@fragment
fn main( @location( 0 ) worldStart : vec3<f32>,
	@location( 1 ) worldEnd : vec3<f32>,
	@location( 2 ) worldPos : vec4<f32>,
	@location( 3 ) nodeVarying6 : vec3<f32>,
	@location( 4 ) nodeVarying7 : vec3<f32>,
	@location( 5 ) nodeVarying8 : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform7, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform8 );
	alpha = 1.0;
	nodeVar9 = 0.0;
	let nodeConst8 = ( render.cameraProjectionMatrix[ 2u ][ 3u ] != -1.0 );

	if ( nodeConst8 ) {

		let nodeConst9 = ( worldEnd.xy - worldStart.xy );
		nodeVar9 = length( ( ( worldStart.xy + ( nodeConst9 * vec2<f32>( clamp( ( dot( ( worldPos.xy - worldStart.xy ), nodeConst9 ) / dot( nodeConst9, nodeConst9 ) ), 0.0, 1.0 ) ) ) ) - worldPos.xy ) );
		

	} else {

		let nodeConst10 = ( normalize( worldPos.xyz ) * vec3<f32>( 100000.0 ) );
		let nodeConst11 = fn134( worldStart, worldEnd, vec3<f32>( 0.0, 0.0, 0.0 ), nodeConst10 );
		nodeVar9 = length( ( ( worldStart + ( ( worldEnd - worldStart ) * vec3<f32>( nodeConst11.x ) ) ) - ( nodeConst10 * vec3<f32>( nodeConst11.y ) ) ) );
		

	}

	let nodeConst12 = ( nodeVar9 / object.nodeUniform10 );
	let nodeConst13 = fwidth( nodeConst12 );
	alpha = ( 1.0 - smoothstep( ( ( - nodeConst13 ) + 0.5 ), ( nodeConst13 + 0.5 ), nodeConst12 ) );
	DiffuseColor.w = ( DiffuseColor.w * alpha );

	if ( ( nodeVarying6.y < 0.5 ) ) {

		nodeVar10 = nodeVarying7;

	} else {

		nodeVar10 = nodeVarying8;

	}

	nodeVar11 = ( DiffuseColor.xyz * nodeVar10 );
	DiffuseColor.x = nodeVar11[ 0 ];
	DiffuseColor.y = nodeVar11[ 1 ];
	DiffuseColor.z = nodeVar11[ 2 ];

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
