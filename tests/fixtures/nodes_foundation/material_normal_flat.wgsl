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
@binding( 0 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform3 : mat3x3<f32>,
	nodeUniform4 : vec2<f32>
};
@binding( 1 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> normalFlat : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> normalView : vec3<f32>;
var<private> nodeVar0 : f32;
var<private> tangentViewFrame : vec3<f32>;
var<private> tangentView : vec3<f32>;
var<private> bitangentViewFrame : vec3<f32>;
var<private> bitangentView : vec3<f32>;
var<private> TBNViewMatrix : mat3x3<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec2<u32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}



@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) nodeVarying4 : vec2<f32>,
	@builtin( front_facing ) isFront : bool ) -> OutputStruct {

	// flow
	// code

	normalFlat = normalize( cross( dpdx( v_positionView ), - dpdy( v_positionView ) ) );
	normalViewGeometry = normalFlat;
	let nodeConst0 = ( ( f32( isFront ) * 2.0 ) - 1.0 );
	normalView = ( normalViewGeometry * vec3<f32>( nodeConst0 ) );
	let nodeConst1 = cross( - dpdy( v_positionView ), normalView );
	let nodeConst2 = dpdx( nodeVarying4 );
	let nodeConst3 = cross( normalView, dpdx( v_positionView ) );
	let nodeConst4 = - dpdy( nodeVarying4 );
	let nodeConst5 = ( ( nodeConst1 * vec3<f32>( nodeConst2.x ) ) + ( nodeConst3 * vec3<f32>( nodeConst4.x ) ) );
	let nodeConst6 = ( ( nodeConst1 * vec3<f32>( nodeConst2.y ) ) + ( nodeConst3 * vec3<f32>( nodeConst4.y ) ) );
	let nodeConst7 = max( dot( nodeConst5, nodeConst5 ), dot( nodeConst6, nodeConst6 ) );

	if ( ( nodeConst7 == 0.0 ) ) {

		nodeVar0 = 0.0;

	} else {

		nodeVar0 = inverseSqrt( nodeConst7 );

	}

	tangentViewFrame = ( nodeConst5 * vec3<f32>( nodeVar0 ) );
	tangentView = tangentViewFrame;
	bitangentViewFrame = ( nodeConst6 * nodeVar0 );
	bitangentView = bitangentViewFrame;
	TBNViewMatrix = mat3x3<f32>( tangentView, bitangentView, normalView );
	nodeVar2 = textureDimensions( nodeUniform2, u32( 0 ) );
	nodeVar1 = textureLoad( nodeUniform2, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( ( object.nodeUniform3 * vec3<f32>( nodeVarying4, 1.0 ) ).xy ) * vec2<f32>( nodeVar2 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar2 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst8 = ( ( nodeVar1 * vec4<f32>( 2.0 ) ) - vec4<f32>( 1.0 ) );

	// result

	output.color = vec4<f32>( normalize( ( TBNViewMatrix * vec3<f32>( ( nodeConst8.xy * ( object.nodeUniform4 * vec2<f32>( nodeConst0 ) ) ), nodeConst8.z ) ) ), 1.0 );

	return output;

}
