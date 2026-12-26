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

struct cameraWorldMatricesStruct {
	value : array< mat4x4<f32>, 2 >
};
@binding( 0 ) @group( 0 )
var<uniform> cameraWorldMatrices : cameraWorldMatricesStruct;

struct nodeUniform4Struct {
	value : array< vec4<f32>, 1 >
};
@binding( 1 ) @group( 0 )
var<uniform> nodeUniform4 : nodeUniform4Struct;

struct nodeUniform5Struct {
	value : array< vec4<f32>, 2 >
};
@binding( 2 ) @group( 0 )
var<uniform> nodeUniform5 : nodeUniform5Struct;

struct objectStruct {
	nodeUniform2 : mat4x4<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform7 : f32
};
@binding( 0 ) @group( 2 )
var<uniform> object : objectStruct;

// vars
var<private> clipped : bool;
var<private> DiffuseColor : vec4<f32>;
var<private> directDiffuse : vec3<f32>;
var<private> directSpecular : vec3<f32>;
var<private> indirectDiffuse : vec3<f32>;
var<private> indirectSpecular : vec3<f32>;
var<private> ambientOcclusion : f32;
var<private> totalDiffuse : vec3<f32>;
var<private> totalSpecular : vec3<f32>;
var<private> outgoingLight : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) @interpolate(flat, either) v_cameraIndex : u32,
	@location( 1 ) v_positionView : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	var nodeVar0 : vec3<f32> = v_positionView;

	for ( var i : i32 = 0; i < 1; i ++ ) {


		if ( ( dot( ( cameraWorldMatrices.value[ v_cameraIndex ] * vec4<f32>( nodeVar0, 1.0 ) ).xyz, nodeUniform4.value[ i ].xyz ) > nodeUniform4.value[ i ].w ) ) {

			discard;
			

		}


	}

	clipped = true;

	for ( var i : i32 = 0; i < 2; i ++ ) {

		clipped = ( ( dot( ( cameraWorldMatrices.value[ v_cameraIndex ] * vec4<f32>( nodeVar0, 1.0 ) ).xyz, nodeUniform5.value[ i ].xyz ) > nodeUniform5.value[ i ].w ) && clipped );

	}


	if ( clipped ) {

		discard;
		

	}

	DiffuseColor = vec4<f32>( object.nodeUniform6, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform7 );
	DiffuseColor.w = 1.0;
	directDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	directSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectDiffuse = vec3<f32>( 0.0, 0.0, 0.0 );
	indirectSpecular = vec3<f32>( 0.0, 0.0, 0.0 );
	ambientOcclusion = 1.0;
	indirectDiffuse = vec4<f32>( 0.0, 0.0, 0.0, 0.0 ).xyz;
	indirectDiffuse = ( vec4<f32>( indirectDiffuse, 1.0 ) + vec4<f32>( 1.0, 1.0, 1.0, 0.0 ) ).xyz;
	indirectDiffuse = ( indirectDiffuse * vec3<f32>( ambientOcclusion ) );
	indirectDiffuse = ( indirectDiffuse * DiffuseColor.xyz );
	totalDiffuse = ( directDiffuse + indirectDiffuse );
	totalSpecular = ( directSpecular + indirectSpecular );
	outgoingLight = ( totalDiffuse + totalSpecular );

	// result

	output.color = max( vec4<f32>( outgoingLight, DiffuseColor.w ), vec4<f32>( 0.0 ) );

	return output;

}
