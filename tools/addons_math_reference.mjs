// Runs three.js' `examples/jsm/math` and `OctreeHelper` for
// `tests/addons_math.rs`, which repeats each case in the same order.
import {
	THREE, load, geometry, vector, randomSource, randomVector, times, print
} from './addons_reference_lib.mjs';

const {
	Box3, BoxGeometry, BufferAttribute, Color, ColorManagement, Group, Matrix4,
	Mesh, Plane, Quaternion, Ray, Sphere, SphereGeometry, TorusKnotGeometry, Vector2, Vector3
} = THREE;
const { Capsule } = await load( 'examples/jsm/math/Capsule.js' );
const { ColorConverter } = await load( 'examples/jsm/math/ColorConverter.js' );
const { ConvexHull } = await load( 'examples/jsm/math/ConvexHull.js' );
const { Lut } = await load( 'examples/jsm/math/Lut.js' );
const { MeshSurfaceSampler } = await load( 'examples/jsm/math/MeshSurfaceSampler.js' );
const { OBB } = await load( 'examples/jsm/math/OBB.js' );
const { Octree } = await load( 'examples/jsm/math/Octree.js' );
const { OctreeHelper } = await load( 'examples/jsm/helpers/OctreeHelper.js' );
const CS = await load( 'examples/jsm/math/ColorSpaces.js' );

const randomBox = random => new Box3().setFromPoints( [ randomVector( random, 4 ), randomVector( random, 4 ) ] );
const randomCapsule = random => new Capsule( randomVector( random, 4 ), randomVector( random, 4 ), 0.1 + random() );
const randomRay = random => new Ray( randomVector( random, 8 ), randomVector( random, 2 ).normalize() );
const box = b => b ? [ vector( b.min ), vector( b.max ) ] : null;

function capsules() {

	const random = randomSource( 1 );
	return times( 200, () => {

		const capsule = randomCapsule( random );
		const hits = capsule.intersectsBox( randomBox( random ) );
		const center = vector( capsule.getCenter( new Vector3() ) );
		capsule.translate( randomVector( random, 2 ) );
		return { hits, center, start: vector( capsule.start ), end: vector( capsule.end ), radius: capsule.radius };

	} );

}

function colors() {

	const random = randomSource( 2 );
	return times( 200, () => {

		const color = ColorConverter.setHSV( new Color(), random() * 3 - 1, random() * 1.2, random() * 1.2 );
		const { h, s, v } = ColorConverter.getHSV( color, {} );
		return { color: color.toArray(), hsv: [ h, s, v ] };

	} );

}

function hull( hull, random ) {

	const index = new Map( hull.vertices.map( ( vertex, i ) => [ vertex, i ] ) );
	const edges = face => [ 0, 1, 2 ].map( i => face.getEdge( i ) );
	return {
		tolerance: hull.tolerance,
		vertices: hull.vertices.map( v => vector( v.point ) ),
		faces: hull.faces.map( face => ( {
			heads: edges( face ).map( e => index.get( e.head() ) ),
			tails: edges( face ).map( e => index.get( e.tail() ) ),
			lengths: edges( face ).map( e => [ e.length(), e.lengthSquared() ] ),
			twins: edges( face ).map( e => [ hull.faces.indexOf( e.twin.face ), edges( e.twin.face ).indexOf( e.twin ) ] ),
			normal: vector( face.normal ),
			midpoint: vector( face.midpoint ),
			area: face.area,
			constant: face.constant,
		} ) ),
		contains: times( 40, () => hull.containsPoint( randomVector( random, 3 ) ) ),
		rays: times( 40, () => vector( hull.intersectRay( randomRay( random ), new Vector3() ) ) ),
	};

}

const pointsOf = g => times( g.attributes.position.count, i => new Vector3().fromBufferAttribute( g.attributes.position, i ) );

function hulls() {

	const random = randomSource( 3 );
	const sets = {
		tetrahedron: [ [ 0, 0, 0 ], [ 1, 0, 0 ], [ 0, 1, 0 ], [ 0, 0, 1 ] ].map( p => new Vector3( ...p ) ),
		box: pointsOf( new BoxGeometry( 1, 2, 3 ) ),
		grid: pointsOf( new BoxGeometry( 2, 2, 2, 3, 3, 3 ) ),
		sphere: pointsOf( new SphereGeometry( 1, 12, 8 ) ),
		knot: pointsOf( new TorusKnotGeometry( 1, 0.4, 24, 6 ) ),
		cloud: times( 200, () => randomVector( random, 3 ) ),
		flat: [ [ 0, 0, 0 ], [ 1, 0, 0 ], [ 0, 1, 0 ], [ 1, 1, 0 ], [ 0.5, 0.5, 0 ] ].map( p => new Vector3( ...p ) ),
	};
	const result = {};
	for ( const [ name, points ] of Object.entries( sets ) ) result[ name ] = hull( new ConvexHull().setFromPoints( points ), random );
	result.object = hull( new ConvexHull().setFromObject( scene() ), random );
	result.few = hull( new ConvexHull().setFromPoints( sets.box.slice( 0, 3 ) ), random );
	return result;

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
		new Vector3( 0.5 + random(), 0.5 + random(), 0.5 + random() )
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

function scene() {

	const group = new Group();
	group.position.set( 0.5, - 1, 0.25 );
	const floor = new Mesh( new BoxGeometry( 8, 0.5, 8, 4, 1, 4 ) );
	const knot = new Mesh( new TorusKnotGeometry( 1, 0.3, 32, 6 ).toNonIndexed() );
	knot.position.set( 1, 2, - 1 );
	knot.scale.set( 1, 1.5, 1 );
	const hidden = new Mesh( new SphereGeometry( 0.5, 6, 4 ) );
	hidden.layers.set( 1 );
	group.add( floor, knot, hidden );
	return group;

}

const triangle = t => [ vector( t.a ), vector( t.b ), vector( t.c ) ];
const tree = o => ( {
	box: box( o.box ),
	triangles: o.triangles.map( triangle ),
	subTrees: o.subTrees.map( tree ),
} );
const collision = c => c ? { normal: vector( c.normal ), depth: c.depth } : null;
const contact = c => c ? { ...collision( c ), point: vector( c.point ) } : null;

function octrees() {

	const octree = new Octree().fromGraphNode( scene() );
	const random = randomSource( 7 );
	const found = ( method, shape ) => {

		const triangles = [];
		octree[ method ]( shape, triangles );
		return triangles.map( triangle );

	};

	const queries = times( 150, () => {

		const capsule = randomCapsule( random );
		const sphere = new Sphere( randomVector( random, 5 ), 0.1 + random() );
		const box3 = randomBox( random );
		const ray = randomRay( random );
		const hit = octree.rayIntersect( ray );
		return {
			capsule: collision( octree.capsuleIntersect( capsule ) ),
			sphere: collision( octree.sphereIntersect( sphere ) ),
			box: collision( octree.boxIntersect( box3 ) ),
			ray: hit ? { distance: hit.distance, triangle: triangle( hit.triangle ), position: vector( hit.position ) } : null,
		};

	} );

	const lists = times( 10, () => ( {
		capsule: found( 'getCapsuleTriangles', randomCapsule( random ) ),
		sphere: found( 'getSphereTriangles', new Sphere( randomVector( random, 5 ), 0.5 ) ),
		box: found( 'getBoxTriangles', randomBox( random ) ),
		ray: found( 'getRayTriangles', randomRay( random ) ),
	} ) );

	const contacts = times( 300, () => {

		const t = new THREE.Triangle( randomVector( random, 4 ), randomVector( random, 4 ), randomVector( random, 4 ) );
		return {
			capsule: contact( octree.triangleCapsuleIntersect( randomCapsule( random ), t ) ),
			sphere: contact( octree.triangleSphereIntersect( new Sphere( randomVector( random, 3 ), random() ), t ) ),
			box: contact( octree.triangleBoxIntersect( randomBox( random ), t ) ),
		};

	} );

	const helper = new OctreeHelper( octree );
	return {
		tree: tree( octree ), bounds: box( octree.bounds ), queries, lists, contacts,
		helper: { type: helper.type, color: helper.material.color.toArray(), geometry: geometry( helper.geometry ) },
	};

}

function colorSpaces() {

	const spaces = {
		[ CS.DisplayP3ColorSpace ]: CS.DisplayP3ColorSpaceImpl,
		[ CS.LinearDisplayP3ColorSpace ]: CS.LinearDisplayP3ColorSpaceImpl,
		[ CS.LinearRec2020ColorSpace ]: CS.LinearRec2020ColorSpaceImpl,
		[ CS.ExtendedSRGBColorSpace ]: CS.ExtendedSRGBColorSpaceImpl,
	};
	ColorManagement.define( spaces );
	const all = [ THREE.LinearSRGBColorSpace, THREE.SRGBColorSpace, ...Object.keys( spaces ) ];
	return {
		convert: all.map( from => all.map( to => ColorManagement.convert( new Color( 0.3, 0.5, 0.7 ), from, to ).toArray() ) ),
		getRGB: all.map( space => new Color( 1, 0.25, 0.125 ).getRGB( new Color(), space ).toArray() ),
		setRGB: all.map( space => new Color().setRGB( 0.5, 0.5, 0.5, space ).toArray() ),
		primaries: all.map( space => ColorManagement.getPrimaries( space ) ),
		luminance: all.map( space => vector( ColorManagement.getLuminanceCoefficients( new Vector3(), space ) ) ),
		style: all.slice( 0, - 1 ).map( space => new Color( 0.3, 0.5, 0.7 ).getStyle( space ) ),
	};

}

print( {
	capsules: capsules(), colors: colors(), hulls: hulls(), luts: luts(), samples: samples(),
	obbs: obbs(), octree: octrees(), colorSpaces: colorSpaces(),
} );
