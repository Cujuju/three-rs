// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct nodeUniform0Struct {
	value : array< vec4<f32> >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> nodeUniform0 : nodeUniform0Struct;

struct nodeUniform1Struct {
	value : array< vec4<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> nodeUniform1 : nodeUniform1Struct;

struct nodeUniform2Struct {
	value : array< vec2<u32> >
};
@binding( 2 ) @group( 0 )
var<storage, read> nodeUniform2 : nodeUniform2Struct;

struct nodeUniform3Struct {
	value : array< vec4<f32> >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> nodeUniform3 : nodeUniform3Struct;

struct nodeUniform4Struct {
	value : array< u32 >
};
@binding( 4 ) @group( 0 )
var<storage, read> nodeUniform4 : nodeUniform4Struct;

struct nodeUniform5Struct {
	value : array< vec4<f32> >
};
@binding( 5 ) @group( 0 )
var<storage, read> nodeUniform5 : nodeUniform5Struct;

struct nodeUniform6Struct {
	value : array< vec4<f32> >
};
@binding( 6 ) @group( 0 )
var<storage, read_write> nodeUniform6 : nodeUniform6Struct;

struct objectStruct {
	nodeUniform7 : u32
};
@binding( 7 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : vec2<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : vec2<f32>;

// codes


@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32>,
	@builtin( subgroup_size ) subgroupSize : u32 ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Seam Stitch / Solve
	if ( instanceIndex >= object.nodeUniform7 ) { return; }

	nodeVar0 = nodeUniform0.value[ instanceIndex ];
	nodeVar1 = ( ( nodeVar0.xyz - nodeUniform1.value[ instanceIndex ].xyz ) * vec3<f32>( nodeUniform1.value[ instanceIndex ].w ) );
	nodeVar2 = nodeUniform1.value[ instanceIndex ].w;

	for ( var i : u32 = nodeUniform2.value[ instanceIndex ].x; i < ( nodeUniform2.value[ instanceIndex ].x + nodeUniform2.value[ instanceIndex ].y ); i ++ ) {

		let nodeConst0 = ( nodeUniform4.value[ i ] >> 3u );
		let nodeConst1 = ( nodeUniform4.value[ i ] & 7u );
		let nodeConst2 = ( nodeConst1 >= 4u );

		if ( nodeConst2 ) {


			if ( ( ( nodeConst1 & 1u ) == 1u ) ) {


				if ( nodeConst2 ) {

					nodeVar5 = nodeUniform5.value[ nodeConst0 ].zw;

				} else {

					nodeVar5 = nodeUniform5.value[ nodeConst0 ].xy;

				}

				nodeVar4 = nodeVar5.x;

			} else {


				if ( nodeConst2 ) {

					nodeVar6 = nodeUniform5.value[ nodeConst0 ].zw;

				} else {

					nodeVar6 = nodeUniform5.value[ nodeConst0 ].xy;

				}

				nodeVar4 = ( 1.0 - nodeVar6.x );

			}


			if ( ( ( nodeConst1 & 2u ) == 2u ) ) {


				if ( nodeConst2 ) {

					nodeVar8 = nodeUniform5.value[ nodeConst0 ].zw;

				} else {

					nodeVar8 = nodeUniform5.value[ nodeConst0 ].xy;

				}

				nodeVar7 = nodeVar8.y;

			} else {


				if ( nodeConst2 ) {

					nodeVar9 = nodeUniform5.value[ nodeConst0 ].zw;

				} else {

					nodeVar9 = nodeUniform5.value[ nodeConst0 ].xy;

				}

				nodeVar7 = ( 1.0 - nodeVar9.y );

			}

			nodeVar3 = ( - ( nodeVar4 * nodeVar7 ) );

		} else {


			if ( ( ( nodeConst1 & 1u ) == 1u ) ) {


				if ( nodeConst2 ) {

					nodeVar11 = nodeUniform5.value[ nodeConst0 ].zw;

				} else {

					nodeVar11 = nodeUniform5.value[ nodeConst0 ].xy;

				}

				nodeVar10 = nodeVar11.x;

			} else {


				if ( nodeConst2 ) {

					nodeVar12 = nodeUniform5.value[ nodeConst0 ].zw;

				} else {

					nodeVar12 = nodeUniform5.value[ nodeConst0 ].xy;

				}

				nodeVar10 = ( 1.0 - nodeVar12.x );

			}


			if ( ( ( nodeConst1 & 2u ) == 2u ) ) {


				if ( nodeConst2 ) {

					nodeVar14 = nodeUniform5.value[ nodeConst0 ].zw;

				} else {

					nodeVar14 = nodeUniform5.value[ nodeConst0 ].xy;

				}

				nodeVar13 = nodeVar14.y;

			} else {


				if ( nodeConst2 ) {

					nodeVar15 = nodeUniform5.value[ nodeConst0 ].zw;

				} else {

					nodeVar15 = nodeUniform5.value[ nodeConst0 ].xy;

				}

				nodeVar13 = ( 1.0 - nodeVar15.y );

			}

			nodeVar3 = ( nodeVar10 * nodeVar13 );

		}

		nodeVar1 = ( nodeVar1 + ( nodeUniform3.value[ nodeConst0 ].xyz * vec3<f32>( nodeVar3 ) ) );
		nodeVar2 = ( nodeVar2 + ( ( abs( nodeVar3 ) * nodeUniform3.value[ nodeConst0 ].w ) * 2.0 ) );

	}

	nodeUniform0.value[ instanceIndex ] = vec4<f32>( clamp( ( nodeVar0.xyz - ( ( nodeVar1 * vec3<f32>( 0.8 ) ) / vec3<f32>( nodeVar2 ) ) ), nodeUniform6.value[ ( instanceIndex * 2u ) ].xyz, nodeUniform6.value[ ( ( instanceIndex * 2u ) + 1u ) ].xyz ), nodeVar0.w );

	

}
