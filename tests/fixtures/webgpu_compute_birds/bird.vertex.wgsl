// Three.js r188 - Node System

// directives


// structs


// uniforms

struct phaseStorageStruct {
	value : array< f32 >
};
@binding( 1 ) @group( 1 )
var<storage, read> phaseStorage : phaseStorageStruct;

struct velocityStorageStruct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 1 )
var<storage, read> velocityStorage : velocityStorageStruct;

struct positionStorageStruct {
	value : array< vec3<f32> >
};
@binding( 3 ) @group( 1 )
var<storage, read> positionStorage : positionStorageStruct;

struct objectStruct {
	nodeUniform4 : f32,
	nodeUniform11 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	cameraProjectionMatrixInverse : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) v_clipSpace : vec4<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> positionLocal : vec3<f32>;

// codes


@vertex
fn main( @builtin( instance_index ) instanceIndex : u32,
	@builtin( vertex_index ) vertexIndex : u32,
	@location( 0 ) position : vec3<f32>,
	@location( 1 ) nodeAttribute0 : vec4<f32>,
	@location( 2 ) nodeAttribute1 : vec4<f32>,
	@location( 3 ) nodeAttribute2 : vec4<f32>,
	@location( 4 ) nodeAttribute3 : vec4<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	positionLocal = ( mat4x4<f32>( nodeAttribute0, nodeAttribute1, nodeAttribute2, nodeAttribute3 ) * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	nodeVar0 = positionLocal;
	nodeVar1 = phaseStorage.value[ instanceIndex ];
	nodeVar2 = normalize( velocityStorage.value[ instanceIndex ] );

	if ( ( ( vertexIndex == 4u ) || ( vertexIndex == 7u ) ) ) {

		nodeVar0.y = ( sin( nodeVar1 ) * 5.0 );
		

	}

	nodeVar2.z = ( nodeVar2.z * -1.0 );
	let nodeConst0 = length( nodeVar2.xz );
	nodeVar3 = ( nodeVar2.x / nodeConst0 );
	nodeVar4 = ( nodeVar2.z / nodeConst0 );
	nodeVar5 = ( nodeVar2.y / 1.0 );
	let nodeConst1 = ( sqrt( ( 1.0 - ( nodeVar2.y * nodeVar2.y ) ) ) / 1.0 );
	var nodeVar6 : vec3<f32> = ( ( mat3x3<f32>( nodeVar3, 0.0, ( - nodeVar4 ), 0.0, 1.0, 0.0, nodeVar4, 0.0, nodeVar3 ) * mat3x3<f32>( nodeConst1, nodeVar5, 0.0, ( - nodeVar5 ), nodeConst1, 0.0, 0.0, 0.0, 1.0 ) ) * ( object.nodeUniform11 * vec4<f32>( nodeVar0, 1.0 ) ).xyz );
	nodeVar6 = ( nodeVar6 + positionStorage.value[ instanceIndex ] );
	let nodeConst2 = ( ( render.cameraProjectionMatrix * render.cameraViewMatrix ) * vec4<f32>( nodeVar6, 1.0 ) );
	varyings.v_clipSpace = nodeConst2;

	// result

	varyings.builtinClipSpace = nodeConst2;

	return varyings;

}
