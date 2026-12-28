// Three.js r187dev - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: vec4<f32>,
	@builtin( frag_depth ) depth : f32
};
var<private> output : OutputStruct;

// uniforms

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> Output : vec4<f32>;

// codes


@fragment
fn main( @location( 0 ) v_positionView : vec3<f32>,
	@location( 1 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	output.depth = ( ( - v_positionView.z ) / 20.0 );

	if ( ( ! ( nodeVarying4.x > 0.5 ) ) ) {

		discard;
		

	}

	DiffuseColor = vec4<f32>( vec4<f32>( 0.25, 0.5, 0.75, 1.0 ).xyz, vec4<f32>( 0.25, 0.5, 0.75, 1.0 ).w );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform2 );
	let nodeConst0 = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst0;

	// result

	output.color = nodeConst0;

	return output;

}
