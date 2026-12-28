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


// vars
var<private> positionViewDirection : vec3<f32>;
var<private> normalViewGeometry : vec3<f32>;
var<private> normalView : vec3<f32>;

// codes
fn V_GGX_SmithCorrelated ( alpha : f32, dotNL : f32, dotNV : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );

	return ( 0.5 / max( ( ( dotNL * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNV * dotNV ) ) ) ) ) + ( dotNV * sqrt( ( nodeConst0 + ( ( 1.0 - nodeConst0 ) * ( dotNL * dotNL ) ) ) ) ) ), 0.000001 ) );

}


fn D_GGX ( alpha : f32, dotNH : f32 ) -> f32 {

	

	let nodeConst0 = ( alpha * alpha );
	let nodeConst1 = ( 1.0 - ( ( dotNH * dotNH ) * ( 1.0 - nodeConst0 ) ) );

	return ( ( nodeConst0 / ( nodeConst1 * nodeConst1 ) ) * 0.3183098861837907 );

}




@fragment
fn main( @location( 0 ) v_positionViewDirection : vec3<f32>,
	@location( 1 ) v_normalViewGeometry : vec3<f32>,
	@location( 2 ) nodeVarying6 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	positionViewDirection = normalize( v_positionViewDirection );
	let nodeConst0 = normalize( vec3<f32>( nodeVarying6.x, nodeVarying6.y, 1.0 ) );
	let nodeConst1 = normalize( ( nodeConst0 + positionViewDirection ) );
	let nodeConst2 = clamp( dot( positionViewDirection, nodeConst1 ), 0.0, 1.0 );
	let nodeConst3 = exp2( ( ( ( nodeConst2 * -5.55473 ) - 6.98316 ) * nodeConst2 ) );
	let nodeConst4 = max( nodeVarying6.x, 0.045 );
	let nodeConst5 = ( nodeConst4 * nodeConst4 );
	normalViewGeometry = normalize( v_normalViewGeometry );
	normalView = normalViewGeometry;

	// result

	output.color = vec4<f32>( ( ( ( ( vec3<f32>( 0.04, 0.5, 1.0 ) * vec3<f32>( ( 1.0 - nodeConst3 ) ) ) + vec3<f32>( ( 1.0 * nodeConst3 ) ) ) * vec3<f32>( V_GGX_SmithCorrelated( nodeConst5, clamp( dot( normalView, nodeConst0 ), 0.0, 1.0 ), clamp( dot( normalView, positionViewDirection ), 0.0, 1.0 ) ) ) ) * vec3<f32>( D_GGX( nodeConst5, clamp( dot( normalView, nodeConst1 ), 0.0, 1.0 ) ) ) ), 1.0 );

	return output;

}
