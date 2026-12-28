// Three.js r188 - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct positionStorageStruct {
	value : array< vec3<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> positionStorage : positionStorageStruct;

struct velocityStorageStruct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> velocityStorage : velocityStorageStruct;

struct objectStruct {
	separation : f32,
	alignment : f32,
	cohesion : f32,
	rayOrigin : vec3<f32>,
	rayDirection : vec3<f32>,
	deltaTime : f32,
	nodeUniform8 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> limit : f32;
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;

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


	// flow -> Birds Velocity
	if ( instanceIndex >= object.nodeUniform8 ) { return; }

	limit = 9.0;
	let nodeConst0 = ( ( object.separation + object.alignment ) + object.cohesion );
	let nodeConst1 = ( object.separation / nodeConst0 );
	let nodeConst2 = ( ( object.separation + object.alignment ) / nodeConst0 );
	let nodeConst3 = ( nodeConst0 * nodeConst0 );
	let birdIndex = instanceIndex;
	nodeVar0 = positionStorage.value[ birdIndex ];
	nodeVar1 = velocityStorage.value[ birdIndex ];
	let nodeConst4 = ( object.rayOrigin - nodeVar0 );
	let nodeConst5 = dot( nodeConst4, object.rayDirection );
	let nodeConst6 = ( object.rayOrigin - ( object.rayDirection * vec3<f32>( nodeConst5 ) ) );
	let nodeConst7 = ( nodeConst6 - nodeVar0 );
	let nodeConst8 = length( nodeConst7 );
	let nodeConst9 = ( nodeConst8 * nodeConst8 );
	const nodeConst10 = 150.0;
	let nodeConst11 = ( nodeConst10 * nodeConst10 );

	if ( ( nodeConst9 < nodeConst11 ) ) {

		nodeVar1 = ( nodeVar1 + ( normalize( nodeConst7 ) * vec3<f32>( ( ( ( ( nodeConst9 / nodeConst11 ) - 1.0 ) * object.deltaTime ) * 100.0 ) ) ) );
		limit = ( limit + 5.0 );
		

	}

	nodeVar2 = nodeVar0;
	nodeVar2.y = ( nodeVar2.y * 2.5 );
	nodeVar1 = ( nodeVar1 - ( ( normalize( nodeVar2 ) * vec3<f32>( object.deltaTime ) ) * vec3<f32>( 5.0 ) ) );

	for ( var i : u32 = 0u; i < 8192u; i ++ ) {


		if ( ( i == birdIndex ) ) {

			continue;
			

		}

		let nodeConst12 = ( positionStorage.value[ i ] - nodeVar0 );
		let nodeConst13 = length( nodeConst12 );

		if ( ( nodeConst13 < 0.0001 ) ) {

			continue;
			

		}

		let nodeConst14 = ( nodeConst13 * nodeConst13 );

		if ( ( nodeConst14 > nodeConst3 ) ) {

			continue;
			

		}

		let nodeConst15 = ( nodeConst14 / nodeConst3 );

		if ( ( nodeConst15 < nodeConst1 ) ) {

			nodeVar1 = ( nodeVar1 - ( normalize( nodeConst12 ) * vec3<f32>( ( ( ( nodeConst1 / nodeConst15 ) - 1.0 ) * object.deltaTime ) ) ) );
			

		} else {


			if ( ( nodeConst15 < nodeConst2 ) ) {

				let nodeConst16 = ( 3.141592653589793 * 2.0 );
				nodeVar1 = ( nodeVar1 + ( normalize( velocityStorage.value[ i ] ) * vec3<f32>( ( ( ( 0.5 - ( cos( ( ( ( nodeConst15 - nodeConst1 ) / ( nodeConst2 - nodeConst1 ) ) * nodeConst16 ) ) * 0.5 ) ) + 0.5 ) * object.deltaTime ) ) ) );
				

			} else {

				let nodeConst17 = ( 1.0 - nodeConst2 );

				if ( ( nodeConst17 == 0.0 ) ) {

					nodeVar3 = 1.0;

				} else {

					nodeVar3 = ( ( nodeConst15 - nodeConst2 ) / nodeConst17 );

				}

				let nodeConst16 = ( 3.141592653589793 * 2.0 );
				nodeVar1 = ( nodeVar1 + ( normalize( nodeConst12 ) * vec3<f32>( ( ( 0.5 - ( ( cos( ( nodeVar3 * nodeConst16 ) ) * -0.5 ) + 0.5 ) ) * object.deltaTime ) ) ) );
				

			}

			

		}


	}


	if ( ( length( nodeVar1 ) > limit ) ) {

		nodeVar1 = ( normalize( nodeVar1 ) * vec3<f32>( limit ) );
		

	}

	velocityStorage.value[ birdIndex ] = nodeVar1;

	

}
