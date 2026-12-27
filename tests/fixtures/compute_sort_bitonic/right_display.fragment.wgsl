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

struct ElementsStruct {
	value : array< u32 >
};
@binding( 0 ) @group( 1 )
var<storage, read> Elements : ElementsStruct;

struct TheInfoStruct {
	value : array< u32 >
};
@binding( 2 ) @group( 1 )
var<storage, read> TheInfo : TheInfoStruct;

struct NextBlockHeightStruct {
	value : array< u32 >
};
@binding( 3 ) @group( 1 )
var<storage, read> NextBlockHeight : NextBlockHeightStruct;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform6 : f32,
	nodeUniform9 : mat4x4<f32>
};
@binding( 1 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec3<f32>;

// codes
fn fn144 ( uvNode : vec2<f32>, gridWidth : u32, gridHeight : u32 ) -> u32 {

	

	let nodeConst0 = ( uvNode * vec2<f32>( f32( gridWidth ), f32( gridHeight ) ) );
	let nodeConst1 = vec2<u32>( u32( floor( nodeConst0.x ) ), u32( floor( nodeConst0.y ) ) );

	return ( ( gridWidth * nodeConst1.y ) + nodeConst1.x );

}


fn fn145 ( colorChanger : f32, gridWidth : f32, gridHeight : f32 ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = vec3<f32>( ( 1.0 - ( colorChanger / ( gridWidth * gridHeight ) ) ) );

	return nodeVar0;

}




@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = fn144( nodeVarying3, u32( object.nodeUniform1 ), u32( object.nodeUniform2 ) );
	nodeVar0 = fn145( f32( Elements.value[ nodeConst0 ] ), object.nodeUniform1, object.nodeUniform2 );

	if ( ( ( object.nodeUniform3 == 1.0 ) && ( ! ( TheInfo.value[ 0u ] == 0u ) ) ) ) {

		nodeVar0.z = f32( ( TheInfo.value[ 0u ] <= 2u ) );
		let nodeConst1 = i32( ( ( nodeConst0 % NextBlockHeight.value[ 0u ] ) < ( NextBlockHeight.value[ 0u ] / 2u ) ) );
		nodeVar0.x = ( nodeVar0.x * f32( nodeConst1 ) );
		nodeVar0.y = ( nodeVar0.y * f32( abs( ( nodeConst1 - 1 ) ) ) );
		

	}

	DiffuseColor = vec4<f32>( nodeVar0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform6 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
