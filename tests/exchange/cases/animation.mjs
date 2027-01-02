import { clip } from '../describe.mjs';

const BIND = [ 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1 ];

export const cases = ( { three } ) => {

	const parse = ( text ) => new three.AnimationLoader().parse( JSON.parse( text ) )
		.map( ( c ) => ( { ...clip( c ), uuid: c.uuid ?? null, blendMode: c.blendMode, userData: c.userData } ) );
	const json = ( name, value ) => ( { name, input: JSON.stringify( value ), parse } );

	const { NumberKeyframeTrack, VectorKeyframeTrack, QuaternionKeyframeTrack, ColorKeyframeTrack, BooleanKeyframeTrack, StringKeyframeTrack } = three;
	const written = new three.AnimationClip( 'every track', - 1, [
		new NumberKeyframeTrack( '.opacity', [ 0, 0.1, 2.5 ], [ 1, 0.3, 0 ] ),
		new VectorKeyframeTrack( '.position', [ 0, 1 ], [ 0, 1, 2, 3, 4, 5 ] ),
		new QuaternionKeyframeTrack( '.quaternion', [ 0, 1 ], [ 0, 0, 0, 1, 0, 1, 0, 0 ] ),
		new ColorKeyframeTrack( '.material.color', [ 0, 3 ], [ 1, 0, 0, 0, 0, 1 ], three.InterpolateDiscrete ),
		new BooleanKeyframeTrack( '.visible', [ 0, 1 ], [ true, false ] ),
	], three.AdditiveAnimationBlendMode );
	written.uuid = 'a-uuid';
	written.userData = { source: 'test' };

	const track = { name: '.x', type: 'number', times: [ 0, 12, 24 ], values: [ 0, 1, 2 ], uuid: 'u' };
	const bare = { name: 'bare', uuid: 'b', tracks: [ track ] };
	return [
		json( 'to_json', [ three.AnimationClip.toJSON( written ) ] ),
		json( 'two_clips', [ bare, { ...bare, name: 'second', uuid: 'c', duration: 3 } ] ),
		json( 'frames_per_second', [ { ...bare, fps: 24 } ] ),
		json( 'keys', [ { ...bare, tracks: [ { name: '.scale', type: 'vector3', keys: [ { time: 0, value: [ 1, 1, 1 ] }, { time: 2, value: [ 2, 3, 4 ] } ] } ] } ] ),
		json( 'no_tracks', [ { ...bare, tracks: [] } ] ),
		json( 'an_object', { name: 'not a list' } ),
		json( 'empty', [] ),
		json( 'unknown_track_type', [ { ...bare, tracks: [ { ...track, type: 'matrix', values: BIND } ] } ] ),
		json( 'no_track_type', [ { ...bare, tracks: [ { ...track, type: undefined } ] } ] ),
	];

};
