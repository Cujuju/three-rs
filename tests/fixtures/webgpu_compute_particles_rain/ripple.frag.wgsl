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

struct nodeUniform1Struct {
	value : array< vec3<f32> >
};
@binding( 0 ) @group( 1 )
var<storage, read> nodeUniform1 : nodeUniform1Struct;

// vars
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
fn main( @location( 0 ) @interpolate(flat, either) nodeVarying3 : u32,
	@location( 1 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = ( nodeUniform1.value[ nodeVarying3 ].x - ( length( ( nodeVarying4 + vec2<f32>( -0.5, -0.5 ) ) ) * 7.0 ) );
	DiffuseColor = vec4<f32>( ( min( nodeConst0, 1.0 ) - ( max( nodeConst0, 1.0 ) - 1.0 ) ) );
	DiffuseColor.w = ( DiffuseColor.w * ( max( ( 1.0 - ( nodeUniform1.value[ nodeVarying3 ].x * 0.3 ) ), 0.0 ) * 0.5 ) );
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
