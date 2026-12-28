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

struct PrefixSumOutputStruct {
	value : array< u32 >
};
@binding( 0 ) @group( 1 )
var<storage, read> PrefixSumOutput : PrefixSumOutputStruct;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform4 : mat4x4<f32>
};
@binding( 1 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec3<f32>;

// codes
fn fn142 ( uvNode : vec2<f32>, gridWidth : u32, gridHeight : u32 ) -> u32 {

	

	let nodeConst0 = ( uvNode * vec2<f32>( f32( gridWidth ), f32( gridHeight ) ) );
	let nodeConst1 = vec2<u32>( u32( floor( nodeConst0.x ) ), u32( floor( nodeConst0.y ) ) );

	return ( ( gridWidth * nodeConst1.y ) + nodeConst1.x );

}


fn fn143 ( colorChanger : f32, gridWidth : f32, gridHeight : f32 ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = vec3<f32>( ( 1.0 - ( colorChanger / ( gridWidth * gridHeight ) ) ) );

	return nodeVar0;

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = fn143( f32( PrefixSumOutput.value[ fn142( nodeVarying3, 128u, 128u ) ] ), 128.0, 128.0 );
	DiffuseColor = vec4<f32>( nodeVar0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
