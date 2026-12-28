// Three.js r188 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: f32
};
var<private> output : OutputStruct;

// uniforms
@binding( 0 ) @group( 1 ) var nodeUniform0 : texture_depth_2d;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform5 : f32,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : f32,
	nodeUniform8 : vec2<f32>,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : f32
};
@binding( 1 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec2<u32>;
var<private> nodeVar2 : f32;
var<private> rayStartPosition : vec3<f32>;
var<private> nodeVar3 : bool;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : bool;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}

fn fn31 ( clipPosition : vec4<f32> ) -> vec2<f32> {

	var nodeVar0 : vec2<f32>;

	nodeVar0 = ( ( ( clipPosition.xy / vec2<f32>( clipPosition.w ) ) * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) );

	return vec2<f32>( nodeVar0.x, ( 1.0 - nodeVar0.y ) );

}


fn fn32 ( viewPosition : vec3<f32>, projectionMatrix : mat4x4<f32> ) -> vec3<f32> {

	

	let nodeConst0 = ( projectionMatrix * vec4<f32>( viewPosition, 1.0 ) );

	return vec3<f32>( fn31( nodeConst0 ), ( nodeConst0.z / nodeConst0.w ) );

}


fn fn33 ( position : vec2<f32> ) -> f32 {

	


	return fract( ( 52.9829189 * fract( dot( position, vec2<f32>( 0.06711056, 0.00583715 ) ) ) ) );

}


fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
fn fn0 ( uv : vec2<f32> ) -> f32 {

	


	return fract( ( sin( tsl_mod_float( dot( uv, vec2<f32>( 12.9898, 78.233 ) ), 3.141592653589793 ) ) * 43758.5453 ) );

}


fn fn29 ( depth : f32, referenceDepth : f32 ) -> bool {

	


	return ( depth < referenceDepth );

}




@fragment
fn main( @location( 0 ) nodeVarying0 : vec2<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar1 = textureDimensions( nodeUniform0, u32( 0 ) );
	nodeVar0 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeVarying0 ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	nodeVar2 = nodeVar0;

	if ( ( nodeVar2 >= 1.0 ) ) {

		discard;
		

	}

	let nodeConst0 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeVarying0.x, ( 1.0 - nodeVarying0.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), nodeVar2 ), 1.0 ) );
	rayStartPosition = ( nodeConst0.xyz / vec3<f32>( nodeConst0.w ) );
	let rayDirection = normalize( ( object.nodeUniform2 * vec4<f32>( ( render.nodeUniform3 - render.nodeUniform4 ), 0.0 ) ).xyz );
	let rayEndPosition = ( rayStartPosition + ( rayDirection * vec3<f32>( object.nodeUniform5 ) ) );
	let nodeConst1 = vec3<f32>( nodeVarying0, nodeVar2 );
	let nodeConst2 = fn32( rayEndPosition, object.nodeUniform6 );
	let offset = ( fract( ( fn33( fragCoord.xy ) + object.nodeUniform7 ) ) + fn0( ( nodeVarying0 + vec2<f32>( 2.0 ) ) ) );
	let nodeConst3 = abs( ( ( nodeConst2.xy - nodeVarying0 ) * object.nodeUniform8 ) );
	let nodeConst4 = i32( ( max( nodeConst3.x, nodeConst3.y ) * clamp( object.nodeUniform9, 0.0, 1.0 ) ) );
	let nodeConst5 = ( nodeConst2 - nodeConst1 );
	nodeVar3 = false;
	nodeVar4 = 0.0;
	nodeVar5 = true;

	for ( var i : i32 = 0; i < nodeConst4; i ++ ) {

		let nodeConst6 = ( ( f32( i ) + offset ) / f32( nodeConst4 ) );
		let nodeConst7 = ( nodeConst1.xy + ( nodeConst5.xy * vec2<f32>( nodeConst6 ) ) );

		if ( ( ( ( nodeConst6 > 1.0 ) || any( ( nodeConst7 < vec2<f32>( 0.0, 0.0 ) ) ) ) || any( ( nodeConst7 > vec2<f32>( 1.0, 1.0 ) ) ) ) ) {

			break;
			

		}

		nodeVar6 = textureLoad( nodeUniform0, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( nodeConst7 ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
		let nodeConst8 = nodeVar6;
		let nodeConst9 = fn29( ( nodeConst1.z + ( nodeConst5.z * nodeConst6 ) ), nodeConst8 );
		let nodeConst10 = nodeVar4;
		let nodeConst11 = nodeVar5;
		nodeVar4 = nodeConst6;
		nodeVar5 = nodeConst9;
		let nodeConst12 = mix( nodeConst1.xy, nodeConst2.xy, nodeConst6 );
		let nodeConst13 = ( object.nodeUniform1 * vec4<f32>( vec3<f32>( ( ( vec2<f32>( nodeConst12.x, ( 1.0 - nodeConst12.y ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) ), mix( nodeConst1.z, nodeConst2.z, nodeConst6 ) ), 1.0 ) );

		if ( ( ( ! nodeConst9 ) && ( ( ( ( object.nodeUniform10 * object.nodeUniform11 ) / ( ( ( object.nodeUniform11 - object.nodeUniform10 ) * nodeConst8 ) - object.nodeUniform11 ) ) - ( nodeConst13.xyz / vec3<f32>( nodeConst13.w ) ).z ) < object.nodeUniform12 ) ) ) {

			nodeVar3 = true;
			break;
			

		}


	}


	if ( nodeVar3 ) {

		nodeVar7 = object.nodeUniform13;

	} else {

		nodeVar7 = 0.0;

	}


	// result

	output.color = ( 1.0 - nodeVar7 );

	return output;

}
