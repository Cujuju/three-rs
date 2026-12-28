// Three.js r187dev - Node System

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
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform3 : mat4x4<f32>,
	nodeUniform4 : mat3x3<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> positionViewDirection : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> NORMAL_normalView : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> matcapUV : vec2<f32>;
var<private> nodeVar0 : vec3<f32>;
var<private> Output : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionViewDirection : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform0, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform1 );
	DiffuseColor.w = 1.0;
	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst0 = normalize( vec3<f32>( positionViewDirection.z, 0.0, ( - positionViewDirection.x ) ) );
	normalViewGeometry = normalize( v_normalViewGeometry );
	NORMAL_normalView = normalViewGeometry;
	normalView = NORMAL_normalView;
	matcapUV = ( ( vec2<f32>( dot( nodeConst0, normalView ), dot( cross( positionViewDirection, nodeConst0 ), normalView ) ) * vec2<f32>( 0.495 ) ) + vec2<f32>( 0.5 ) );
	nodeVar0 = ( DiffuseColor.xyz * vec3<f32>( mix( 0.2, 0.8, matcapUV.y ) ) );
	DiffuseColor.x = nodeVar0[ 0 ];
	DiffuseColor.y = nodeVar0[ 1 ];
	DiffuseColor.z = nodeVar0[ 2 ];
	let nodeConst1 = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst1;

	// result

	output.color = nodeConst1;

	return output;

}
