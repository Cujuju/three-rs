import { geometry } from '../describe.mjs';

export const binary = true;

const HEADER = 4096, SECTION_HEADER = 1024;
const SH_COMPONENTS = [ 0, 9, 24, 45, 70 ];

// `three` packs no .ksplat file, so every case is written here: `sections` of
// `splats` splats whose values follow from a counter.
function ksplat( { level = 0, version = [ 0, 1 ], sections = [ {} ], count, range = [ 0, 0 ], maxSections = sections.length, cut = 0 }, toHalf ) {

	let seed = 1;
	const next = () => ( seed = ( seed * 48271 ) % 0x7fffffff ) / 0x7fffffff;
	const total = sections.reduce( ( sum, { splats = 3 } ) => sum + splats, 0 );
	const header = Buffer.alloc( HEADER );
	header.set( version );
	[ maxSections, sections.length, total, count ?? total ].forEach( ( v, i ) => header.writeUInt32LE( v, 4 + i * 4 ) );
	header.writeUInt16LE( level, 20 );
	range.forEach( ( v, i ) => header.writeFloatLE( v, 36 + i * 4 ) );

	const heads = [], bodies = [];
	for ( const { splats = 3, maxSplats = splats, sh = 0, bucketSize = 2, full = 0, partial = [], buckets = full + partial.length, scaleRange = 0, blockSize = 5 } of sections ) {

		const head = Buffer.alloc( SECTION_HEADER );
		const BUCKET_BYTES = 12;
		[ splats, maxSplats, bucketSize, buckets ].forEach( ( v, i ) => head.writeUInt32LE( v, i * 4 ) );
		head.writeFloatLE( blockSize, 16 );
		head.writeUInt16LE( BUCKET_BYTES, 20 );
		head.writeUInt32LE( scaleRange, 24 );
		head.writeUInt32LE( full, 32 );
		head.writeUInt32LE( partial.length, 36 );
		head.writeUInt16LE( sh, 40 );
		heads.push( head );

		const body = [];
		const put = ( bytes, write ) => {

			const b = Buffer.alloc( bytes );
			write( b );
			body.push( b );

		};

		const f32 = ( v ) => put( 4, ( b ) => b.writeFloatLE( v ) );
		const f16 = ( v ) => put( 2, ( b ) => b.writeUInt16LE( toHalf( v ) ) );
		const float = level === 0 ? f32 : f16;
		partial.forEach( ( length ) => put( 4, ( b ) => b.writeUInt32LE( length ) ) );
		for ( let i = 0; i < buckets * 3; i ++ ) f32( next() * 20 - 10 );
		for ( let i = 0; i < maxSplats; i ++ ) {

			for ( let c = 0; c < 3; c ++ ) {

				if ( level === 0 ) f32( next() * 20 - 10 );
				else put( 2, ( b ) => b.writeUInt16LE( Math.floor( next() * 65535 ) ) );

			}

			for ( let c = 0; c < 3; c ++ ) float( next() );
			for ( let c = 0; c < 4; c ++ ) float( next() * 2 - 1 );
			for ( let c = 0; c < 4; c ++ ) put( 1, ( b ) => b.writeUInt8( Math.floor( next() * 256 ) ) );
			for ( let c = 0; c < ( SH_COMPONENTS[ sh ] || 0 ); c ++ ) {

				if ( level === 2 ) put( 1, ( b ) => b.writeUInt8( Math.floor( next() * 256 ) ) );
				else float( next() * 3 - 1.5 );

			}

		}

		bodies.push( ...body );

	}

	const out = Buffer.concat( [ header, ...heads, ...bodies ] );
	return out.subarray( 0, out.length - cut );

}

export const cases = async ( { addon, three } ) => {

	const { KSPLATLoader } = await addon( 'loaders/KSPLATLoader.js' );
	const parse = ( data ) => geometry( new KSPLATLoader().parse( data ) );
	const input = ( options ) => ksplat( options, three.DataUtils.toHalfFloat );
	const buckets = { splats: 7, full: 2, partial: [ 1, 2 ] };

	return [
		{ name: 'level_0', input: input( {} ), parse },
		{ name: 'level_0_sh_3', input: input( { sections: [ { sh: 3 } ] } ), parse },
		{ name: 'level_1_sh_2', input: input( { level: 1, sections: [ { ...buckets, sh: 2 } ] } ), parse },
		{ name: 'level_2_sh_3', input: input( { level: 2, sections: [ { ...buckets, sh: 3 } ] } ), parse },
		{ name: 'level_2_range', input: input( { level: 2, range: [ - 3, 0.5 ], sections: [ { ...buckets, sh: 1, scaleRange: 1000 } ] } ), parse },
		{ name: 'sections_of_different_degree', input: input( { level: 1, sections: [ { ...buckets, sh: 1 }, { splats: 0 }, { ...buckets, sh: 3 }, buckets ] } ), parse },
		{ name: 'spare_capacity', input: input( { level: 1, sections: [ { ...buckets, maxSplats: 9 }, buckets ] } ), parse },
		{ name: 'no_buckets', input: input( { level: 0, sections: [ { buckets: 0 } ] } ), parse },
		{ name: 'no_splats', input: input( { sections: [] } ), parse },
		{ name: 'too_few_buckets', input: input( { level: 1, sections: [ { ...buckets, splats: 8 } ] } ), parse },
		{ name: 'count_too_high', input: input( { count: 4 } ), parse },
		{ name: 'count_too_low', input: input( { count: 2 } ), parse },
		{ name: 'degree_4', input: input( { sections: [ { sh: 4 } ] } ), parse },
		{ name: 'level_3', input: input( { level: 3 } ), parse },
		{ name: 'version_0_0', input: input( { version: [ 0, 0 ] } ), parse },
		{ name: 'version_1_1', input: input( { version: [ 1, 1 ] } ), parse },
		{ name: 'version_0_2', input: input( { version: [ 0, 2 ] } ), parse },
		{ name: 'too_many_splats', input: input( { count: 10000001 } ), parse },
		{ name: 'section_headers_cut', input: input( { maxSections: 3 } ), parse },
		{ name: 'cut', input: input( { cut: 1 } ), parse },
		{ name: 'empty', input: '', parse },
	];

};
