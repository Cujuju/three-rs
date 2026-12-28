// Runs three.js' own `PropertyBinding`, `SkeletonUtils`, `MorphAnimMesh` and
// `MorphBlendMesh` under node and prints what they do, for
// `tests/animation_targets.rs` to compare the port with.
//
//   node tools/animation_targets_reference.mjs <three.js checkout>
//
// Reads one JSON object from stdin:
//   { "bindings": [ { "object", "path", "values" } ] }
//
// Prints one JSON object:
//   { "bindings": [ null | { "before", "after", "rotation", "quaternion", "uv" } ],
//     "retarget": { name: [ [ position, quaternion, scale ] per bone ] },
//     "clips": { name: { "source": pose left behind, "duration", "tracks": [ { "name", "times", "values" } ] } },
//     "morphAnim": [ influences per step ], "morphBlend": [ influences per step ],
//     "morphBlendRanges": { name: [ start, end, duration ] } }
//
// The objects and scenarios are spelled out here and again in the Rust test;
// a change to one is a change to both.

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const load = file => import( pathToFileURL( path.resolve( process.argv[ 2 ], file ) ).href );
const THREE = await load( 'build/three.module.js' );
const { IESSpotLight, ProjectorLight } = await load( 'build/three.webgpu.js' );
const SkeletonUtils = await load( 'examples/jsm/utils/SkeletonUtils.js' );
const { MorphAnimMesh } = await load( 'examples/jsm/misc/MorphAnimMesh.js' );
const { MorphBlendMesh } = await load( 'examples/jsm/misc/MorphBlendMesh.js' );

if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, got r${ THREE.REVISION }` );

// Failed bindings are expected and reported as null.
console.error = () => {};
console.warn = () => {};

function morphGeometry( names ) {

	const geometry = new THREE.BoxGeometry();
	geometry.morphAttributes.position = names.map( name => {

		const attribute = geometry.attributes.position.clone();
		attribute.name = name;
		return attribute;

	} );
	return geometry;

}

function chain( names, y ) {

	const bones = names.map( name => {

		const bone = new THREE.Bone();
		bone.name = name;
		bone.position.set( 0, y, 0 );
		return bone;

	} );
	for ( let i = 1; i < bones.length; i ++ ) bones[ i - 1 ].add( bones[ i ] );
	return bones;

}

function skinned( names, y ) {

	const bones = chain( names, y );
	const mesh = new THREE.SkinnedMesh( new THREE.BoxGeometry(), new THREE.MeshBasicMaterial() );
	mesh.add( bones[ 0 ] );
	mesh.bind( new THREE.Skeleton( bones ) );
	return mesh;

}

const objects = {

	mesh() {

		const material = new THREE.MeshPhysicalMaterial( { map: new THREE.Texture(), shadowSide: THREE.FrontSide } );
		const mesh = new THREE.Mesh( morphGeometry( [ 'smile', '' ] ), material );
		const child = new THREE.Object3D();
		child.name = 'child';
		mesh.add( child );
		return mesh;

	},
	materials: () => new THREE.Mesh( new THREE.BoxGeometry(), [ new THREE.MeshBasicMaterial(), new THREE.MeshBasicMaterial() ] ),
	skinned: () => skinned( [ 'hip', 'spine', 'head' ], 1 ),
	ies: () => new IESSpotLight( 0xffffff, 2 ),
	projector: () => Object.assign( new ProjectorLight( 0xffffff, 2 ), { aspect: 1 } ),
	spot: () => new THREE.SpotLight( 0xffffff, 2 ),
	point: () => new THREE.PointLight( 0xffffff, 2 ),
	hemisphere: () => new THREE.HemisphereLight( 0xffffff, 0x000000, 1 ),
	rectArea: () => new THREE.RectAreaLight( 0xffffff, 2, 4, 5 ),
	probe: () => new THREE.LightProbe(),
	sprite: () => new THREE.Sprite( new THREE.SpriteMaterial() ),

};

function bind( { object, path, values } ) {

	const root = objects[ object ]();
	const binding = new THREE.PropertyBinding( root, path );
	binding.bind();
	if ( binding.getValue === binding._getValue_unavailable ) return null;

	const read = () => {

		const buffer = new Array( values.length ).fill( 0 );
		binding.getValue( buffer, 0 );
		return buffer.map( Number );

	};
	const before = read();
	binding.setValue( values, 0 );
	// An array of materials has a `map` too: the method.
	const map = root.material?.map?.isTexture ? root.material.map : null;
	if ( map ) map.updateMatrix();
	return {
		before,
		after: read(),
		rotation: root.rotation.toArray().slice( 0, 3 ),
		quaternion: root.quaternion.toArray(),
		uv: map && ! path.includes( 'map.matrix' ) ? map.matrix.toArray() : null,
	};

}

// SkeletonUtils

const axis = ( x, y, z, angle ) => new THREE.Quaternion().setFromAxisAngle( new THREE.Vector3( x, y, z ).normalize(), angle );

function rigs() {

	const source = skinned( [ 'hip', 'spine', 'head' ], 1 );
	source.position.set( 0.5, 0, - 0.25 );
	source.scale.setScalar( 2 );
	const target = skinned( [ 'Pelvis', 'Torso', 'Skull', 'Hat' ], 1.5 );
	target.position.set( 3, 1, 2 );
	target.quaternion.copy( axis( 0, 1, 0, 0.4 ) );
	const holder = new THREE.Object3D();
	holder.position.set( 1, 2, 3 );
	holder.add( target );
	holder.updateMatrixWorld( true );
	source.updateMatrixWorld( true );
	return { source, target };

}

const names = { Pelvis: 'hip', Torso: 'spine', Skull: 'head' };

const retargetOptions = {
	defaults: () => ( { names } ),
	hip: () => ( { names, hipInfluence: new THREE.Vector3( 1, 0.5, 0 ), hipPosition: new THREE.Vector3( 0.1, 0.2, 0.3 ), scale: 0.5 } ),
	offsets: () => ( { names, localOffsets: { Torso: new THREE.Matrix4().makeRotationX( 0.3 ) } } ),
	keepNothing: () => ( { names, preserveBoneMatrix: false, preserveBonePositions: false } ),
	targetMatrix: () => ( { names, useTargetMatrix: true } ),
	getBoneName: () => ( { getBoneName: bone => names[ bone.name ], hip: 'spine' } ),
};

const poseOf = bones => bones.map( bone => [ bone.position.toArray(), bone.quaternion.toArray(), bone.scale.toArray() ] );

function poseSource( source ) {

	const bones = source.skeleton.bones;
	bones[ 0 ].position.set( 0.25, 1.5, 0.5 );
	bones[ 0 ].quaternion.copy( axis( 1, 0, 0, 0.5 ) );
	bones[ 1 ].quaternion.copy( axis( 0, 1, 1, - 0.7 ) );
	bones[ 2 ].quaternion.copy( axis( 1, 2, 3, 1.1 ) );

}

const retarget = {};
for ( const name in retargetOptions ) {

	const { source, target } = rigs();
	poseSource( source );
	SkeletonUtils.retarget( target, source, retargetOptions[ name ]() );
	retarget[ name ] = poseOf( target.skeleton.bones );

}

{

	const { source, target } = rigs();
	poseSource( source );
	SkeletonUtils.retarget( target.skeleton, source.skeleton, { names } );
	retarget.skeletons = poseOf( target.skeleton.bones );

}

function sourceClip() {

	const times = [ 0, 0.25, 0.5, 0.75, 1 ];
	const turns = times.flatMap( t => axis( 0, 0, 1, t ).toArray() );
	return new THREE.AnimationClip( 'walk', - 1, [
		new THREE.VectorKeyframeTrack( '.bones[hip].position', times, times.flatMap( t => [ t, 1 + t * t, - t ] ) ),
		new THREE.QuaternionKeyframeTrack( '.bones[hip].quaternion', times, turns ),
		new THREE.QuaternionKeyframeTrack( '.bones[head].quaternion', [ 0, 1 ], [ ...axis( 1, 0, 0, 0 ).toArray(), ...axis( 1, 0, 0, 1 ).toArray() ] ),
	] );

}

const clipOptions = {
	defaults: () => ( { names } ),
	firstFrame: () => ( { names, useFirstFramePosition: true, fps: 10 } ),
	trimmed: () => ( { names, fps: 20, trim: [ 0.25, 0.75 ] } ),
};

const clips = {};
const clipJSON = ( clip, source ) => ( {
	source: poseOf( source.skeleton.bones ),
	name: clip.name,
	duration: clip.duration,
	tracks: clip.tracks.map( track => ( { name: track.name, times: Array.from( track.times ), values: Array.from( track.values ) } ) ),
} );
for ( const name in clipOptions ) {

	const { source, target } = rigs();
	clips[ name ] = clipJSON( SkeletonUtils.retargetClip( target, source, sourceClip(), clipOptions[ name ]() ), source );

}

{

	const { source, target } = rigs();
	clips.skeleton = clipJSON( SkeletonUtils.retargetClip( target, source.skeleton, sourceClip(), { names } ), source );

}

// MorphAnimMesh

const morphAnim = [];
{

	const frames = [ 'run_1', 'run_2', 'run_3', 'jump_1', 'jump_2' ];
	const mesh = new MorphAnimMesh( morphGeometry( frames ), new THREE.MeshBasicMaterial() );
	const sequence = list => list.map( name => ( { name } ) );
	mesh.animations = [
		THREE.AnimationClip.CreateFromMorphTargetSequence( 'run', sequence( frames.slice( 0, 3 ) ), 10 ),
		THREE.AnimationClip.CreateFromMorphTargetSequence( 'jump', sequence( frames.slice( 3 ) ), 10 ),
	];
	const step = delta => {

		mesh.updateAnimation( delta );
		morphAnim.push( mesh.morphTargetInfluences.slice() );

	};

	mesh.playAnimation( 'run', 4 );
	[ 0, 0.05, 0.1, 0.1 ].forEach( step );
	mesh.setDirectionBackward();
	[ 0.07, 0.2 ].forEach( step );
	mesh.setDirectionForward();
	mesh.playAnimation( 'jump', 6 );
	[ 0, 0.03, 0.04 ].forEach( step );

}

// MorphBlendMesh

const morphBlend = [];
const morphBlendRanges = {};
{

	const mesh = new MorphBlendMesh( morphGeometry( [ 'walk_01', 'walk_02', 'walk_03', '', 'Jump1', 'Jump2' ] ), new THREE.MeshBasicMaterial() );
	mesh.autoCreateAnimations( 5 );
	for ( const name in mesh.animationsMap ) {

		const { start, end, duration } = mesh.animationsMap[ name ];
		morphBlendRanges[ name ] = [ start, end, duration ];

	}

	const step = delta => {

		mesh.update( delta );
		morphBlend.push( mesh.morphTargetInfluences.slice() );

	};

	mesh.playAnimation( 'walk' );
	mesh.setAnimationWeight( 'walk', 0.8 );
	[ 0.05, 0.1, 0.1, 0.1, 0.2 ].forEach( step );
	mesh.setAnimationDirectionBackward( 'walk' );
	[ 0.1, 0.1, 0.2 ].forEach( step );
	mesh.playAnimation( 'Jump' );
	mesh.animationsMap.Jump.mirroredLoop = true;
	mesh.setAnimationDuration( 'Jump', 0.5 );
	[ 0.1, 0.3, 0.2, 0.3, 0.1 ].forEach( step );
	mesh.stopAnimation( 'walk' );
	mesh.setAnimationFPS( 'Jump', 8 );
	mesh.setAnimationTime( 'Jump', 0.01 );
	[ 0.02, 0.02 ].forEach( step );

}

const input = JSON.parse( fs.readFileSync( 0, 'utf8' ) );

process.stdout.write( JSON.stringify( {
	bindings: input.bindings.map( bind ),
	retarget,
	clips,
	morphAnim,
	morphBlend,
	morphBlendRanges,
} ) );
