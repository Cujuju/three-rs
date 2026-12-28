// Three.js r188 - Node System

// directives


// structs


// uniforms
@binding( 3 ) @group( 1 ) var nodeUniform0 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform7 : u32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform12 : mat3x3<f32>,
	nodeUniform13 : vec3<f32>,
	nodeUniform14 : f32,
	nodeUniform16 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform8 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform22 : vec3<f32>,
	nodeUniform23 : f32,
	nodeUniform24 : f32,
	nodeUniform17 : vec3<f32>,
	nodeUniform21 : vec3<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) v_normalViewGeometry : vec3<f32>,
	@location( 1 ) v_positionViewDirection : vec3<f32>,
	@location( 2 ) v_positionView : vec3<f32>,
	@location( 3 ) @interpolate(flat, either) nodeVarying5 : u32,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> normalLocal : vec3<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> modelViewMatrix : mat4x4<f32>;
var<private> positionLocal : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes

fn tsl_inverse_mat3( m : mat3x3<f32> ) -> mat3x3<f32> {

	let a00 = m[ 0 ][ 0 ]; let a01 = m[ 0 ][ 1 ]; let a02 = m[ 0 ][ 2 ];
	let a10 = m[ 1 ][ 0 ]; let a11 = m[ 1 ][ 1 ]; let a12 = m[ 1 ][ 2 ];
	let a20 = m[ 2 ][ 0 ]; let a21 = m[ 2 ][ 1 ]; let a22 = m[ 2 ][ 2 ];

	let b01 = a22 * a11 - a12 * a21;
	let b11 = - a22 * a10 + a12 * a20;
	let b21 = a21 * a10 - a11 * a20;

	let det = a00 * b01 + a01 * b11 + a02 * b21;

	return mat3x3<f32>(
		b01, ( - a22 * a01 + a02 * a21 ), ( a12 * a01 - a02 * a11 ),
		b11, ( a22 * a00 - a02 * a20 ), ( - a12 * a00 + a02 * a10 ),
		b21, ( - a21 * a00 + a01 * a20 ), ( a11 * a00 - a01 * a10 )
	) * ( 1.0 / det );

}



@vertex
fn main( @builtin( instance_index ) instanceIndex : u32,
	@location( 0 ) skinIndex : vec4<u32>,
	@location( 1 ) position : vec3<f32>,
	@location( 2 ) skinWeight : vec4<f32>,
	@location( 3 ) normal : vec3<f32>,
	@location( 4 ) nodeAttribute3 : vec4<f32>,
	@location( 5 ) nodeAttribute4 : vec4<f32>,
	@location( 6 ) nodeAttribute5 : vec4<f32>,
	@location( 7 ) nodeAttribute6 : vec4<f32> ) -> VaryingsStruct {

	// flow
	// code

	let nodeConst0 = i32( textureDimensions( nodeUniform0, 0 ).x );
	let nodeConst1 = ( i32( skinIndex.x ) * 4 );
	let nodeConst2 = ( nodeConst1 / nodeConst0 );
	let nodeConst3 = ( nodeConst1 - ( nodeConst2 * nodeConst0 ) );
	let nodeConst4 = i32( textureDimensions( nodeUniform0, 0 ).x );
	let nodeConst5 = ( i32( skinIndex.y ) * 4 );
	let nodeConst6 = ( nodeConst5 / nodeConst4 );
	let nodeConst7 = ( nodeConst5 - ( nodeConst6 * nodeConst4 ) );
	let nodeConst8 = i32( textureDimensions( nodeUniform0, 0 ).x );
	let nodeConst9 = ( i32( skinIndex.z ) * 4 );
	let nodeConst10 = ( nodeConst9 / nodeConst8 );
	let nodeConst11 = ( nodeConst9 - ( nodeConst10 * nodeConst8 ) );
	let nodeConst12 = i32( textureDimensions( nodeUniform0, 0 ).x );
	let nodeConst13 = ( i32( skinIndex.w ) * 4 );
	let nodeConst14 = ( nodeConst13 / nodeConst12 );
	let nodeConst15 = ( nodeConst13 - ( nodeConst14 * nodeConst12 ) );
	positionLocal = position;
	nodeVar0 = textureLoad( nodeUniform0, vec2<i32>( nodeConst3, nodeConst2 ), u32( 0u ) );
	nodeVar1 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst3 + 1 ), nodeConst2 ), u32( 0u ) );
	nodeVar2 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst3 + 2 ), nodeConst2 ), u32( 0u ) );
	nodeVar3 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst3 + 3 ), nodeConst2 ), u32( 0u ) );
	let nodeConst16 = ( object.nodeUniform2 * vec4<f32>( positionLocal, 1.0 ) );
	nodeVar4 = textureLoad( nodeUniform0, vec2<i32>( nodeConst7, nodeConst6 ), u32( 0u ) );
	nodeVar5 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst7 + 1 ), nodeConst6 ), u32( 0u ) );
	nodeVar6 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst7 + 2 ), nodeConst6 ), u32( 0u ) );
	nodeVar7 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst7 + 3 ), nodeConst6 ), u32( 0u ) );
	nodeVar8 = textureLoad( nodeUniform0, vec2<i32>( nodeConst11, nodeConst10 ), u32( 0u ) );
	nodeVar9 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst11 + 1 ), nodeConst10 ), u32( 0u ) );
	nodeVar10 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst11 + 2 ), nodeConst10 ), u32( 0u ) );
	nodeVar11 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst11 + 3 ), nodeConst10 ), u32( 0u ) );
	nodeVar12 = textureLoad( nodeUniform0, vec2<i32>( nodeConst15, nodeConst14 ), u32( 0u ) );
	nodeVar13 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst15 + 1 ), nodeConst14 ), u32( 0u ) );
	nodeVar14 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst15 + 2 ), nodeConst14 ), u32( 0u ) );
	nodeVar15 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst15 + 3 ), nodeConst14 ), u32( 0u ) );
	positionLocal = ( object.nodeUniform1 * ( ( ( ( ( skinWeight.x * mat4x4<f32>( nodeVar0, nodeVar1, nodeVar2, nodeVar3 ) ) * nodeConst16 ) + ( ( skinWeight.y * mat4x4<f32>( nodeVar4, nodeVar5, nodeVar6, nodeVar7 ) ) * nodeConst16 ) ) + ( ( skinWeight.z * mat4x4<f32>( nodeVar8, nodeVar9, nodeVar10, nodeVar11 ) ) * nodeConst16 ) ) + ( ( skinWeight.w * mat4x4<f32>( nodeVar12, nodeVar13, nodeVar14, nodeVar15 ) ) * nodeConst16 ) ) ).xyz;
	normalLocal = normal;
	let nodeConst17 = ( i32( skinIndex.x ) * 4 );
	let nodeConst18 = i32( textureDimensions( nodeUniform0, 0 ).x );
	let nodeConst19 = ( nodeConst17 / nodeConst18 );
	let nodeConst20 = ( nodeConst17 - ( nodeConst19 * nodeConst18 ) );
	nodeVar16 = textureLoad( nodeUniform0, vec2<i32>( nodeConst20, nodeConst19 ), u32( 0u ) );
	nodeVar17 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst20 + 1 ), nodeConst19 ), u32( 0u ) );
	nodeVar18 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst20 + 2 ), nodeConst19 ), u32( 0u ) );
	nodeVar19 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst20 + 3 ), nodeConst19 ), u32( 0u ) );
	let nodeConst21 = ( i32( skinIndex.y ) * 4 );
	let nodeConst22 = i32( textureDimensions( nodeUniform0, 0 ).x );
	let nodeConst23 = ( nodeConst21 / nodeConst22 );
	let nodeConst24 = ( nodeConst21 - ( nodeConst23 * nodeConst22 ) );
	nodeVar20 = textureLoad( nodeUniform0, vec2<i32>( nodeConst24, nodeConst23 ), u32( 0u ) );
	nodeVar21 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst24 + 1 ), nodeConst23 ), u32( 0u ) );
	nodeVar22 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst24 + 2 ), nodeConst23 ), u32( 0u ) );
	nodeVar23 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst24 + 3 ), nodeConst23 ), u32( 0u ) );
	let nodeConst25 = ( i32( skinIndex.z ) * 4 );
	let nodeConst26 = i32( textureDimensions( nodeUniform0, 0 ).x );
	let nodeConst27 = ( nodeConst25 / nodeConst26 );
	let nodeConst28 = ( nodeConst25 - ( nodeConst27 * nodeConst26 ) );
	nodeVar24 = textureLoad( nodeUniform0, vec2<i32>( nodeConst28, nodeConst27 ), u32( 0u ) );
	nodeVar25 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst28 + 1 ), nodeConst27 ), u32( 0u ) );
	nodeVar26 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst28 + 2 ), nodeConst27 ), u32( 0u ) );
	nodeVar27 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst28 + 3 ), nodeConst27 ), u32( 0u ) );
	let nodeConst29 = ( i32( skinIndex.w ) * 4 );
	let nodeConst30 = i32( textureDimensions( nodeUniform0, 0 ).x );
	let nodeConst31 = ( nodeConst29 / nodeConst30 );
	let nodeConst32 = ( nodeConst29 - ( nodeConst31 * nodeConst30 ) );
	nodeVar28 = textureLoad( nodeUniform0, vec2<i32>( nodeConst32, nodeConst31 ), u32( 0u ) );
	nodeVar29 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst32 + 1 ), nodeConst31 ), u32( 0u ) );
	nodeVar30 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst32 + 2 ), nodeConst31 ), u32( 0u ) );
	nodeVar31 = textureLoad( nodeUniform0, vec2<i32>( ( nodeConst32 + 3 ), nodeConst31 ), u32( 0u ) );
	normalLocal = ( mat3x3<f32>( ( ( object.nodeUniform1 * ( ( ( skinWeight.x * mat4x4<f32>( nodeVar16, nodeVar17, nodeVar18, nodeVar19 ) + skinWeight.y * mat4x4<f32>( nodeVar20, nodeVar21, nodeVar22, nodeVar23 ) ) + skinWeight.z * mat4x4<f32>( nodeVar24, nodeVar25, nodeVar26, nodeVar27 ) ) + skinWeight.w * mat4x4<f32>( nodeVar28, nodeVar29, nodeVar30, nodeVar31 ) ) ) * object.nodeUniform2 )[ 0 ].xyz, ( ( object.nodeUniform1 * ( ( ( skinWeight.x * mat4x4<f32>( nodeVar16, nodeVar17, nodeVar18, nodeVar19 ) + skinWeight.y * mat4x4<f32>( nodeVar20, nodeVar21, nodeVar22, nodeVar23 ) ) + skinWeight.z * mat4x4<f32>( nodeVar24, nodeVar25, nodeVar26, nodeVar27 ) ) + skinWeight.w * mat4x4<f32>( nodeVar28, nodeVar29, nodeVar30, nodeVar31 ) ) ) * object.nodeUniform2 )[ 1 ].xyz, ( ( object.nodeUniform1 * ( ( ( skinWeight.x * mat4x4<f32>( nodeVar16, nodeVar17, nodeVar18, nodeVar19 ) + skinWeight.y * mat4x4<f32>( nodeVar20, nodeVar21, nodeVar22, nodeVar23 ) ) + skinWeight.z * mat4x4<f32>( nodeVar24, nodeVar25, nodeVar26, nodeVar27 ) ) + skinWeight.w * mat4x4<f32>( nodeVar28, nodeVar29, nodeVar30, nodeVar31 ) ) ) * object.nodeUniform2 )[ 2 ].xyz ) * normalLocal );
	positionLocal = ( mat4x4<f32>( nodeAttribute3, nodeAttribute4, nodeAttribute5, nodeAttribute6 ) * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	let nodeConst33 = mat4x4<f32>( nodeAttribute3, nodeAttribute4, nodeAttribute5, nodeAttribute6 );
	normalLocal = normalize( ( transpose( tsl_inverse_mat3( mat3x3<f32>( nodeConst33[ 0 ].xyz, nodeConst33[ 1 ].xyz, nodeConst33[ 2 ].xyz ) ) ) * normalLocal ) );
	varyings.nodeVarying5 = instanceIndex;
	varyings.v_normalViewGeometry = normalize( ( render.cameraViewMatrix * vec4<f32>( ( object.nodeUniform12 * normalLocal ), 0.0 ) ).xyz );
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform16 );
	varyings.v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	varyings.v_positionViewDirection = ( - varyings.v_positionView );
	VERTEX_v_modelViewProjection = ( render.cameraProjectionMatrix * vec4<f32>( varyings.v_positionView, 1.0 ) );

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
