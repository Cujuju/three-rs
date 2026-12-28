// Three.js r188 - Node System

// directives


// structs


// uniforms

struct nodeUniform0Struct {
	value : array< vec4<f32> >
};
@binding( 0 ) @group( 0 )
var<storage, read> nodeUniform0 : nodeUniform0Struct;

// varyings

struct VaryingsStruct {
	@location( 0 ) nodeVarying0 : vec3<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars


// codes


@vertex
fn main( @builtin( vertex_index ) vertexIndex : u32,
	@location( 0 ) position : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	varyings.nodeVarying0 = nodeUniform0.value[ vertexIndex ].xyz;

	// result

	varyings.builtinClipSpace = vec4<f32>( position.xy, 0.0, 1.0 );

	return varyings;

}
