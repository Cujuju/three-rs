// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : vec2<f32>,
	
};
var<private> output : OutputType;

// uniforms

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform2 : mat3x3<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : vec2<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> normalWorldGeometry : vec3<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) v_normalWorldGeometry : vec3<f32> ) -> OutputType {

	// flow
	// code

	nodeVar0 = ( vec3<f32>( 0.0, 4.5, 0.0 ) - v_positionWorld );
	normalWorldGeometry = normalize( v_normalWorldGeometry );
	let nodeConst0 = ( vec4<f32>( ( ( vec3<f32>( ( ( v_positionWorld.x * -0.1 ) + 0.4 ), 0.4, ( ( v_positionWorld.x * 0.1 ) + 0.4 ) ) + vec3<f32>( ( ( max( dot( normalize( nodeVar0 ), ( - normalWorldGeometry ) ), 0.0 ) * 24.0 ) / ( dot( nodeVar0, nodeVar0 ) + 1.0 ) ) ) ) * vec3<f32>( ( fract( ( object.nodeUniform3 * 0.618 ) ) + 0.5 ) ) ), 1.0 ) * vec4<f32>( object.nodeUniform4 ) );
	output.m0 = nodeConst0;
	let nodeConst1 = dot( nodeConst0.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	let nodeConst2 = vec2<f32>( dot( nodeConst0.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), ( nodeConst1 * nodeConst1 ) );
	output.m1 = nodeConst2;

	// result

	return output;

}
