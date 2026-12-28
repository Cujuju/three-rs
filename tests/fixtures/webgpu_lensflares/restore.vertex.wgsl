// Three.js r188 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : vec2<f32>,
	nodeUniform3 : vec3<f32>
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying0 : vec2<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars


// codes


@vertex
fn main( @location( 0 ) uv : vec2<f32>,
	@location( 1 ) position : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	varyings.nodeVarying0 = uv;

	// result

	varyings.builtinClipSpace = vec4<f32>( ( ( position.xy * object.nodeUniform2 ) + object.nodeUniform3.xy ), object.nodeUniform3.z, 1.0 );

	return varyings;

}
