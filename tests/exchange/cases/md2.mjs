import { clip, geometry } from '../describe.mjs';

export const binary = true;

// A model of `frames.length` frames, `VERTICES` vertices and two triangles.
const VERTICES = 4;
function md2( { frames, triangles = [ [ 0, 1, 2, 0, 1, 2 ], [ 2, 3, 0, 2, 1, 0 ] ], normal = 5, ident = 844121161, version = 8, end = 0 } ) {

	const HEADER = 68, uvs = [ [ 0, 0 ], [ 32, 16 ], [ - 5, 64 ] ];
	const offsetTris = HEADER + uvs.length * 4;
	const offsetFrames = offsetTris + triangles.length * 12;
	const frameSize = 40 + VERTICES * 4;
	const total = offsetFrames + frames.length * frameSize;
	const out = Buffer.alloc( total );
	[ ident, version, 64, 64, frameSize, 0, VERTICES, uvs.length, triangles.length, 0, frames.length,
		HEADER, HEADER, offsetTris, offsetFrames, total, total + end ].forEach( ( v, i ) => out.writeInt32LE( v, i * 4 ) );
	uvs.flat().forEach( ( v, i ) => out.writeInt16LE( v, HEADER + i * 2 ) );
	triangles.flat().forEach( ( v, i ) => out.writeUInt16LE( v, offsetTris + i * 2 ) );
	frames.forEach( ( name, f ) => {

		const at = offsetFrames + f * frameSize;
		[ 0.1, 0.25, 0.3, - 1, 2, f ].forEach( ( v, i ) => out.writeFloatLE( v, at + i * 4 ) );
		out.write( name, at + 24, 16, 'latin1' );
		for ( let v = 0; v < VERTICES; v ++ ) out.set( [ v * 40, 255 - v, v * f, normal + v ], at + 40 + v * 4 );

	} );
	return out;

}

export const cases = async ( { addon } ) => {

	const { MD2Loader } = await addon( 'loaders/MD2Loader.js' );
	const parse = ( data ) => {

		const g = new MD2Loader().parse( data );
		return {
			geometry: geometry( g ),
			animations: g.animations.map( clip ),
			morphTargetNames: ( g.morphAttributes.position || [] ).map( ( { name } ) => name ),
		};

	};

	const frames = [ 'stand01', 'stand02', 'run1', 'run2', 'run3', 'crouch' ];
	return [
		{ name: 'ogro', asset: 'models/md2/ogro/ogro.md2', parse },
		{ name: 'ogro_weapon', asset: 'models/md2/ogro/weapon.md2', parse },
		{ name: 'ratamahatta', asset: 'models/md2/ratamahatta/ratamahatta.md2', parse },
		{ name: 'clips', input: md2( { frames } ), parse },
		{ name: 'one_frame', input: md2( { frames: [ 'pose1' ] } ), parse },
		{ name: 'full_length_name', input: md2( { frames: [ 'abcdefghijklmno1', 'abcdefghijklmno2' ] } ), parse },
		{ name: 'indices_out_of_range', input: md2( { frames, triangles: [ [ 0, 9, 2, 0, 1, 7 ] ] } ), parse },
		{ name: 'no_triangles', input: md2( { frames, triangles: [] } ), parse },
		{ name: 'unknown_normal', input: md2( { frames, normal: 161 } ), parse },
		{ name: 'no_frames', input: md2( { frames: [] } ), parse },
		{ name: 'wrong_ident', input: md2( { frames, ident: 1 } ), parse },
		{ name: 'wrong_version', input: md2( { frames, version: 7 } ), parse },
		{ name: 'wrong_length', input: md2( { frames, end: 1 } ), parse },
		{ name: 'empty', input: '', parse },
	];

};
