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
	nodeUniform0 : mat4x4<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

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
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = - dpdy( v_positionWorld );
	let nodeConst1 = dpdx( v_positionWorld );
	let nodeConst2 = cross( nodeConst1, nodeConst0 );
	let nodeConst3 = max( dot( nodeConst2, nodeConst2 ), 1e-30 );
	let nodeConst4 = ( cross( nodeConst0, nodeConst2 ) / vec3<f32>( nodeConst3 ) );
	let nodeConst5 = ( nodeVarying4 * vec2<f32>( object.nodeUniform1 ) );
	let nodeConst6 = dpdx( nodeConst5 );
	let nodeConst7 = ( cross( nodeConst2, nodeConst1 ) / vec3<f32>( nodeConst3 ) );
	let nodeConst8 = - dpdy( nodeConst5 );
	let nodeConst9 = ( ( nodeConst4 * vec3<f32>( nodeConst6.x ) ) + ( nodeConst7 * vec3<f32>( nodeConst8.x ) ) );
	let nodeConst10 = ( ( nodeConst4 * vec3<f32>( nodeConst6.y ) ) + ( nodeConst7 * vec3<f32>( nodeConst8.y ) ) );
	let nodeConst11 = ( dot( nodeConst9, nodeConst9 ) + dot( nodeConst10, nodeConst10 ) );
	let nodeConst12 = cross( nodeConst9, nodeConst10 );
	let nodeConst13 = dot( nodeConst12, nodeConst12 );
	let nodeConst14 = ( ( nodeConst11 + sqrt( max( ( ( nodeConst11 * nodeConst11 ) - ( nodeConst13 * 4.0 ) ), 0.0 ) ) ) * 0.5 );
	let nodeConst15 = clamp( log2( max( max( ( sqrt( nodeConst14 ) / object.nodeUniform2 ), ( object.nodeUniform2 / sqrt( max( ( nodeConst13 / max( nodeConst14, 1e-30 ) ), 1e-30 ) ) ) ), 1.0 ) ), 0.0, 1.0 );
	DiffuseColor = vec4<f32>( mix( mix( vec3<f32>( 0.02121901037134225, 0.6583748172725346, 0.10702310296918527 ), vec3<f32>( 1.0, 0.7454042095350284, 0.02955683443236377 ), clamp( ( nodeConst15 * 2.0 ), 0.0, 1.0 ) ), vec3<f32>( 0.8631572134510892, 0.02955683443236377, 0.02121901037134225 ), clamp( ( ( nodeConst15 * 2.0 ) - 1.0 ), 0.0, 1.0 ) ), 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform3 );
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
