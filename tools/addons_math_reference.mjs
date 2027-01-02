// Runs three.js' `examples/jsm/math` for `tests/addons_math.rs`, which repeats
// each case in the same order.
//
//   node tools/addons_math_reference.mjs <three.js checkout>
import { THREE, load, vector, randomSource, randomVector, times, print } from './addons_reference_lib.mjs';

const {
	Box3, BoxGeometry, BufferAttribute, Color, Matrix4, Mesh, Plane, Quaternion,
	Ray, Sphere, SphereGeometry, Vector2, Vector3
} = THREE;
const { ColorConverter } = await load( 'examples/jsm/math/ColorConverter.js' );
const { Lut } = await load( 'examples/jsm/math/Lut.js' );
const { MeshSurfaceSampler } = await load( 'examples/jsm/math/MeshSurfaceSampler.js' );
const { OBB } = await load( 'examples/jsm/math/OBB.js' );

const randomBox = random => new Box3().setFromPoints( [ randomVector( random, 4 ), randomVector( random, 4 ) ] );
const randomRay = random => new Ray( randomVector( random, 8 ), randomVector( random, 2 ).normalize() );

function colors() {

	const random = randomSource( 2 );
	return times( 200, () => {

		const color = ColorConverter.setHSV( new Color(), random() * 3 - 1, random() * 1.2, random() * 1.2 );
		const { h, s, v } = ColorConverter.getHSV( color, {} );
		return { color: color.toArray(), hsv: [ h, s, v ] };

	} );

}

function luts() {

	const cases = [ [ 'rainbow', 32 ], [ 'cooltowarm', 8 ], [ 'blackbody', 1 ], [ 'grayscale', 100 ], [ 'custom', 10 ], [ 'unknown', 5 ] ];
	return cases.map( ( [ name, count ] ) => {

		const lut = new Lut();
		lut.addColorMap( 'custom', [ [ 0, 0x112233 ], [ 0.35, 0xff8000 ], [ 1, 0x00ff7f ] ] );
		lut.setColorMap( name, count ).setMin( - 2 ).setMax( 6 );
		const context = {
			getImageData: ( x, y, w, h ) => context.image = { data: new Uint8ClampedArray( w * h * 4 ).map( ( _, i ) => i % 4 === 3 ? 255 : 0 ) },
			putImageData() {},
		};
		lut.updateCanvas( { getContext: () => context } );
		return {
			n: lut.n,
			lut: lut.lut.map( c => c.toArray() ),
			colors: times( 41, i => lut.getColor( - 3 + i / 4 )?.toArray() ?? null ),
			canvas: Array.from( context.image.data ),
		};

	} );

}

function samples() {

	const weighted = new BoxGeometry( 1, 2, 3 );
	const count = weighted.attributes.position.count;
	const values = randomSource( 4 );
	weighted.setAttribute( 'color', new BufferAttribute( Float32Array.from( { length: count * 3 }, values ), 3 ) );
	weighted.setAttribute( 'weight', new BufferAttribute( Float32Array.from( { length: count }, ( _, i ) => i % 3 ), 1 ) );
	const bare = new SphereGeometry( 1, 8, 6 ).toNonIndexed();
	bare.deleteAttribute( 'normal' );
	bare.deleteAttribute( 'uv' );

	const sample = ( geometry, weight ) => {

		const sampler = new MeshSurfaceSampler( new Mesh( geometry ) )
			.setWeightAttribute( weight ).setRandomGenerator( randomSource( 5 ) ).build();
		return times( 100, () => {

			const [ position, normal, color, uv ] = [ new Vector3(), new Vector3(), new Color(), new Vector2() ];
			sampler.sample( position, normal, color, uv );
			return {
				position: vector( position ), normal: vector( normal ),
				color: geometry.attributes.color ? color.toArray() : null,
				uv: geometry.attributes.uv ? vector( uv ) : null,
			};

		} );

	};

	return { weighted: sample( weighted, 'weight' ), area: sample( weighted, null ), bare: sample( bare, null ) };

}

function obbs() {

	const random = randomSource( 6 );
	const matrix = () => new Matrix4().compose(
		randomVector( random, 4 ),
		new Quaternion( random() - 0.5, random() - 0.5, random() - 0.5, random() - 0.5 ).normalize(),
		// half of them mirrored
		new Vector3( ( 0.5 + random() ) * ( random() < 0.5 ? - 1 : 1 ), 0.5 + random(), 0.5 + random() )
	);
	const obb = () => new OBB().fromBox3( randomBox( random ) ).applyMatrix4( matrix() );
	const json = o => [ vector( o.center ), vector( o.halfSize ), o.rotation.toArray() ];

	return times( 200, () => {

		const [ a, b ] = [ obb(), obb() ];
		const point = randomVector( random, 6 );
		const box3 = randomBox( random );
		const sphere = new Sphere( randomVector( random, 6 ), random() );
		const plane = new Plane( randomVector( random, 2 ).normalize(), random() * 4 - 2 );
		const ray = randomRay( random );
		return {
			a: json( a ),
			size: vector( a.getSize( new Vector3() ) ),
			clamped: vector( a.clampPoint( point, new Vector3() ) ),
			contains: a.containsPoint( point ),
			box3: a.intersectsBox3( box3 ),
			sphere: a.intersectsSphere( sphere ),
			obb: [ a.intersectsOBB( b ), a.intersectsOBB( b, 0.5 ), a.intersectsOBB( a ) ],
			plane: a.intersectsPlane( plane ),
			ray: vector( a.intersectRay( ray, new Vector3() ) ),
			hits: a.intersectsRay( ray ),
			equals: [ a.equals( a.clone() ), a.equals( b ) ],
		};

	} );

}

print( { colors: colors(), luts: luts(), samples: samples(), obbs: obbs() } );
