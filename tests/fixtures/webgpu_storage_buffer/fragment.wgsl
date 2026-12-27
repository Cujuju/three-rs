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

struct nodeUniform0Struct {
	value : array< f32 >
};
@binding( 0 ) @group( 1 )
var<storage, read> nodeUniform0 : nodeUniform0Struct;

struct nodeUniform1Struct {
	value : array< vec2<f32> >
};
@binding( 1 ) @group( 1 )
var<storage, read> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform2Struct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 1 )
var<storage, read> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform3Struct {
	value : array< vec4<f32> >
};
@binding( 3 ) @group( 1 )
var<storage, read> nodeUniform3 : nodeUniform3Struct;

struct objectStruct {
	nodeUniform4 : f32,
	nodeUniform7 : mat4x4<f32>
};
@binding( 4 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : u32;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) nodeVarying3 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = u32( floor( ( nodeVarying3.x * 32.0 ) ) );

	if ( ( nodeVar0 >= 32u ) ) {

		nodeVar0 = ( 32u - 1u );
		

	}

	nodeVar1 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( nodeVarying3.y > 0.0 ) ) {

		nodeVar2 = nodeUniform0.value[ nodeVar0 ];
		nodeVar1 = vec3<f32>( ( floor( ( ( nodeVar2 / 32.0 ) * 32.0 ) ) / 32.0 ), 0.0, 0.0 );
		

	}


	if ( ( nodeVarying3.y > 0.25 ) ) {

		nodeVar3 = nodeUniform1.value[ nodeVar0 ];
		nodeVar1 = vec3<f32>( 0.0, ( floor( ( ( nodeVar3.x / 32.0 ) * 32.0 ) ) / 32.0 ), 0.0 );
		

	}


	if ( ( nodeVarying3.y > 0.5 ) ) {

		nodeVar4 = nodeUniform2.value[ nodeVar0 ];
		nodeVar1 = vec3<f32>( 0.0, 0.0, ( floor( ( ( nodeVar4.x / 32.0 ) * 32.0 ) ) / 32.0 ) );
		

	}


	if ( ( nodeVarying3.y > 0.75 ) ) {

		nodeVar5 = nodeUniform3.value[ nodeVar0 ];
		let nodeConst0 = ( floor( ( ( nodeVar5.x / 32.0 ) * 32.0 ) ) / 32.0 );
		nodeVar1 = vec3<f32>( nodeConst0, nodeConst0, nodeConst0 );
		

	}

	DiffuseColor = vec4<f32>( nodeVar1, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform4 );
	DiffuseColor.w = 1.0;

	// result

	output.color = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
