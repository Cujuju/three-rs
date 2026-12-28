import { clip, f32, numbers, object } from '../describe.mjs';

const TWO_JOINTS = `HIERARCHY
ROOT Hips
{
	OFFSET 1.5 0 -2
	CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation
	JOINT Chest
	{
		OFFSET 0 5.21 0
		CHANNELS 3 Zrotation Xrotation Yrotation
		End Site
		{
			OFFSET 0 3 0
		}
	}
	joint Leg
	{
		OFFSET 1 -4 0
		CHANNELS 3 Yrotation Zrotation Xrotation
		End Site
		{
			OFFSET 0 -7 0.25
		}
	}
}
MOTION
Frames: 3
Frame Time: 0.033333
8.03 35.01 88.36 -3.41 14.78 -164.35 13.09 40.30 -24.60 7.88 43.80 0.00
7.81 35.10 86.47 -3.78 12.94 -166.97 12.64 42.57 -22.34 7.67 43.61 0.00
7.5 35 86 -4 370 -720 12 45 1e1 90 .5 -0
`;

export const cases = async ( { three, addon } ) => {

	const { BVHLoader } = await addon( 'loaders/BVHLoader.js' );

	const parse = ( text, options ) => {

		const loader = Object.assign( new BVHLoader(), options );
		const { skeleton, clip: animation } = loader.parse( text );
		const want = {
			bones: skeleton.bones.map( ( bone ) => bone.name ),
			root: object( skeleton.bones[ 0 ] ),
			clip: clip( animation ),
		};

		// V8 and libm can round nearly cancelling rotation terms differently.
		// Use the numeric comparison precision before hashing quaternion values.
		const precision = 1e-12;
		for ( const [ i, track ] of animation.tracks.entries() ) {

			if ( track.ValueTypeName === 'quaternion' ) {

				want.clip.tracks[ i ].values = f32( track.values.map( ( v ) => Math.sign( v ) * Math.round( Math.abs( v ) / precision ) * precision ) );

			}

		}

		// The clip has to bind to the skeleton it came with.
		const mixer = new three.AnimationMixer( skeleton.bones[ 0 ] );
		mixer.clipAction( animation ).play();
		want.poses = [ 0.01, 0.0405 ].map( ( step ) => {

			mixer.update( step );
			return skeleton.bones.map( ( bone ) => [ numbers( bone.position ), numbers( bone.quaternion ) ] );

		} );
		return want;

	};

	const edit = ( name, from, to ) => {

		if ( ! TWO_JOINTS.includes( from ) ) throw new Error( `${ name }: nothing to edit` );
		return { name, input: TWO_JOINTS.replace( from, to ), parse };

	};

	return [
		{ name: 'pirouette', asset: 'models/bvh/pirouette.bvh', parse },
		{ name: 'two_joints', input: TWO_JOINTS, parse },
		{ name: 'crlf_and_blank_lines', input: '\r\n\r\n' + TWO_JOINTS.replaceAll( '\n', '\r\n  \r\n' ), parse },
		{ name: 'rotations_only', input: TWO_JOINTS, options: { animateBonePositions: false }, parse },
		{ name: 'positions_only', input: TWO_JOINTS, options: { animateBoneRotations: false }, parse },
		edit( 'no_frames', 'Frames: 3', 'Frames: 0' ),
		edit( 'fewer_frames_than_lines', 'Frames: 3', 'Frames: 2' ),
		edit( 'unknown_channel', '3 Yrotation Zrotation', '3 Wrotation Zrotation' ),
		edit( 'channel_count_cuts_the_list', 'CHANNELS 3 Yrotation', 'CHANNELS 2 Yrotation' ),
		edit( 'value_is_not_a_number', '8.03', 'x' ),
		edit( 'more_frames_than_lines', 'Frames: 3', 'Frames: 4' ),
		edit( 'too_few_values', ' 90 .5 -0', '' ),
		edit( 'no_hierarchy', 'HIERARCHY', 'HIERARCHIES' ),
		edit( 'no_motion', 'MOTION', '' ),
		edit( 'no_frame_count', 'Frames: 3', 'Frames:' ),
		edit( 'no_frame_time', 'Frame Time: 0.033333', 'Frame Time:' ),
		edit( 'no_brace', 'ROOT Hips\n{', 'ROOT Hips' ),
		edit( 'no_offset', 'OFFSET 1.5 0 -2', 'ORIGIN 1.5 0 -2' ),
		edit( 'short_offset', 'OFFSET 1.5 0 -2', 'OFFSET 1.5 0' ),
		edit( 'offset_is_not_a_number', 'OFFSET 1.5 0 -2', 'OFFSET 1.5 0 z' ),
		edit( 'no_channels', 'CHANNELS 6 Xposition', 'CHANNEL 6 Xposition' ),
		edit( 'child_of_an_end_site', 'OFFSET 0 3 0', 'OFFSET 0 3 0\nJOINT Hat\n{\nOFFSET 0 0 0\nCHANNELS 0\n}' ),
		{ name: 'cut_short', input: TWO_JOINTS.slice( 0, 120 ), parse },
		{ name: 'empty', input: '', parse },
	];

};
