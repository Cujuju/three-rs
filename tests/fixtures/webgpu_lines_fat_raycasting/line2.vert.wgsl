// Three.js r188 - Node System

// directives


// structs


// uniforms

struct renderStruct {
	cameraWorldMatrix : mat4x4<f32>,
	cameraProjectionMatrixInverse : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraProjectionMatrix : mat4x4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform5 : mat4x4<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform10 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) worldStart : vec3<f32>,
	@location( 1 ) worldEnd : vec3<f32>,
	@location( 2 ) worldPos : vec4<f32>,
	@location( 3 ) nodeVarying6 : vec3<f32>,
	@location( 4 ) nodeVarying7 : vec3<f32>,
	@location( 5 ) nodeVarying8 : vec3<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> modelViewMatrix : mat4x4<f32>;
var<private> start : vec4<f32>;
var<private> end : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec3<f32>;

// codes
fn fn133 ( start : vec4<f32>, end : vec4<f32> ) -> f32 {

	var nodeVar0 : f32;


	if ( ( render.cameraProjectionMatrix[ 2u ][ 2u ] > 0.0 ) ) {

		nodeVar0 = ( ( - render.cameraProjectionMatrix[ 3u ][ 2u ] ) / ( render.cameraProjectionMatrix[ 2u ][ 2u ] + 1.0 ) );

	} else {

		nodeVar0 = ( ( render.cameraProjectionMatrix[ 3u ][ 2u ] * -0.5 ) / render.cameraProjectionMatrix[ 2u ][ 2u ] );

	}


	return ( ( nodeVar0 - start.z ) / ( end.z - start.z ) );

}




@vertex
fn main( @location( 0 ) position : vec3<f32>,
	@location( 1 ) instanceStart : vec3<f32>,
	@location( 2 ) instanceEnd : vec3<f32>,
	@location( 3 ) instanceColorStart : vec3<f32>,
	@location( 4 ) instanceColorEnd : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform5 );
	start = ( modelViewMatrix * vec4<f32>( instanceStart, 1.0 ) );
	end = ( modelViewMatrix * vec4<f32>( instanceEnd, 1.0 ) );
	varyings.worldStart = start.xyz;
	varyings.worldEnd = end.xyz;
	let nodeConst0 = ( render.cameraProjectionMatrix[ 2u ][ 3u ] == -1.0 );

	if ( nodeConst0 ) {


		if ( ( ( start.z < 0.0 ) && ( end.z > 0.0 ) ) ) {

			end = vec4<f32>( mix( start.xyz, end.xyz, fn133( start, end ) ), end.w );
			

		} else {


			if ( ( ( end.z < 0.0 ) && ( start.z >= 0.0 ) ) ) {

				start = vec4<f32>( mix( end.xyz, start.xyz, fn133( end, start ) ), start.w );
				

			}

			

		}

		

	}

	nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );

	if ( ( position.y < 0.5 ) ) {

		nodeVar1 = start;

	} else {

		nodeVar1 = end;

	}

	varyings.worldPos = nodeVar1;

	if ( ( position.x < 0.0 ) ) {

		let nodeConst1 = normalize( ( end.xyz - start.xyz ) );

		if ( nodeConst0 ) {

			nodeVar3 = normalize( mix( start.xyz, end.xyz, 0.5 ) );

		} else {

			nodeVar3 = vec3<f32>( 0.0, 0.0, -1.0 );

		}

		let nodeConst2 = normalize( cross( nodeConst1, nodeVar3 ) );
		let nodeConst3 = ( object.nodeUniform6 * 0.5 );
		nodeVar2 = ( nodeConst2 * vec3<f32>( nodeConst3 ) );

	} else {

		let nodeConst1 = normalize( ( end.xyz - start.xyz ) );

		if ( nodeConst0 ) {

			nodeVar4 = normalize( mix( start.xyz, end.xyz, 0.5 ) );

		} else {

			nodeVar4 = vec3<f32>( 0.0, 0.0, -1.0 );

		}

		let nodeConst2 = normalize( cross( nodeConst1, nodeVar4 ) );
		let nodeConst3 = ( object.nodeUniform6 * 0.5 );
		nodeVar2 = ( - ( nodeConst2 * vec3<f32>( nodeConst3 ) ) );

	}

	varyings.worldPos = ( varyings.worldPos + vec4<f32>( nodeVar2, 0.0 ) );

	if ( ( position.y < 0.5 ) ) {

		let nodeConst1 = normalize( ( end.xyz - start.xyz ) );
		let nodeConst3 = ( object.nodeUniform6 * 0.5 );
		nodeVar5 = ( - ( nodeConst1 * vec3<f32>( nodeConst3 ) ) );

	} else {

		let nodeConst1 = normalize( ( end.xyz - start.xyz ) );
		let nodeConst3 = ( object.nodeUniform6 * 0.5 );
		nodeVar5 = ( nodeConst1 * vec3<f32>( nodeConst3 ) );

	}

	varyings.worldPos = ( varyings.worldPos + vec4<f32>( nodeVar5, 0.0 ) );
	let nodeConst1 = normalize( ( end.xyz - start.xyz ) );

	if ( nodeConst0 ) {

		nodeVar6 = normalize( mix( start.xyz, end.xyz, 0.5 ) );

	} else {

		nodeVar6 = vec3<f32>( 0.0, 0.0, -1.0 );

	}

	let nodeConst2 = normalize( cross( nodeConst1, nodeVar6 ) );
	let nodeConst4 = cross( nodeConst1, nodeConst2 );
	let nodeConst3 = ( object.nodeUniform6 * 0.5 );
	varyings.worldPos = ( varyings.worldPos + vec4<f32>( ( nodeConst4 * vec3<f32>( nodeConst3 ) ), 0.0 ) );

	if ( ( ( position.y > 1.0 ) || ( position.y < 0.0 ) ) ) {

		varyings.worldPos = ( varyings.worldPos - vec4<f32>( ( ( nodeConst4 * vec3<f32>( 2.0 ) ) * vec3<f32>( nodeConst3 ) ), 0.0 ) );
		

	}

	nodeVar0 = ( render.cameraProjectionMatrix * varyings.worldPos );
	nodeVar7 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( position.y < 0.5 ) ) {

		let nodeConst5 = ( render.cameraProjectionMatrix * start );
		nodeVar8 = ( nodeConst5.xyz / vec3<f32>( nodeConst5.w ) );

	} else {

		let nodeConst6 = ( render.cameraProjectionMatrix * end );
		nodeVar8 = ( nodeConst6.xyz / vec3<f32>( nodeConst6.w ) );

	}

	nodeVar7 = nodeVar8;

	if ( ( nodeVar0.w > 0.0 ) ) {

		nodeVar0.z = ( nodeVar7.z * nodeVar0.w );
		

	}

	let nodeConst7 = ( render.cameraProjectionMatrixInverse * nodeVar0 );
	positionLocal = ( ( object.nodeUniform1 * render.cameraWorldMatrix ) * vec4<f32>( ( nodeConst7.xyz / vec3<f32>( nodeConst7.w ) ), 1.0 ) ).xyz;
	varyings.nodeVarying6 = position;
	varyings.nodeVarying7 = instanceColorStart;
	varyings.nodeVarying8 = instanceColorEnd;
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
