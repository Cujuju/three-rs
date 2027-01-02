import { clip, number, numbers, object } from '../describe.mjs';
import { material, recordRequests, texture } from '../materials.mjs';
import { light, skin } from '../nodes.mjs';

export const binary = true;

// An FBX text file: nodes from `[ name, attributes, ...content ]`, where a
// string is a line of its own.
const write = ( nodes, indent = '' ) => nodes.map( ( node ) => {

	if ( typeof node === 'string' ) return `${ indent }${ node }\n`;
	const [ name, attributes, ...content ] = node;
	return `${ indent }${ name }: ${ attributes } {\n${ write( content, indent + '\t' ) }${ indent }}\n`;

} ).join( '' );
const file = ( ...nodes ) => `; FBX 7.4.0 project file\n${ write( [ [ 'FBXHeaderExtension', '', 'FBXVersion: 7400' ], ...nodes ] ) }`;

const numbersNode = ( name, values ) => [ name, `*${ values.length }`, `a: ${ values.join( ',' ) }` ];
const P = ( name, type, ...values ) => `P: "${ name }", "${ type }", "", "A",${ values.map( ( v ) => typeof v === 'string' ? `"${ v }"` : v ).join( ',' ) }`;
const properties = ( ...list ) => [ 'Properties70', '', ...list ];
const vector = ( name, ...v ) => P( name, name.startsWith( 'Lcl' ) ? name : 'Vector3D', ...v );
const layer = ( name, mapping, reference, ...content ) => [ name, 0, `MappingInformationType: "${ mapping }"`, `ReferenceInformationType: "${ reference }"`, ...content ];

const model = ( id, name, type, ...list ) => [ 'Model', `${ id }, "Model::${ name }", "${ type }"`, properties( ...list ) ];
const mesh = ( id, ...content ) => [ 'Geometry', `${ id }, "Geometry::g", "Mesh"`, ...content ];
const attribute = ( id, type, ...list ) => [ 'NodeAttribute', `${ id }, "NodeAttribute::", "${ type }"`, properties( ...list ) ];
const materialNode = ( id, name, shading, ...list ) => [ 'Material', `${ id }, "Material::${ name }", ""`, `ShadingModel: "${ shading }"`, properties( ...list ) ];
const objects = ( ...nodes ) => [ 'Objects', '', ...nodes ];
const oo = ( from, to ) => `C: "OO",${ from },${ to }`;
const op = ( from, to, property ) => `C: "OP",${ from },${ to }, "${ property }"`;
const connections = ( ...list ) => [ 'Connections', '', ...list ];
const scene = ( nodes, links, ...rest ) => file( ...rest, objects( ...nodes ), connections( ...links ) );

// A quad, a triangle and a concave pentagon.
const vertices = numbersNode( 'Vertices', [ 0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0, 2, 0, 0.5, 2, 1, 0, 1.2, 0.5, 0 ] );
const polygons = numbersNode( 'PolygonVertexIndex', [ 0, 1, 2, - 4, 1, 4, - 3, 1, 4, 5, 2, - 7 ] );
const shape = [ vertices, polygons ];
const normals = numbersNode( 'Normals', Array.from( { length: 36 }, ( _, i ) => ( i % 7 ) / 7 ) );

const seconds = ( s ) => s * 46186158000;
const curve = ( id, times, values ) => [ 'AnimationCurve', `${ id }, "AnimCurve::", ""`, numbersNode( 'KeyTime', times.map( seconds ) ), numbersNode( 'KeyValueFloat', values ) ];
const curveNode = ( id, name ) => [ 'AnimationCurveNode', `${ id }, "AnimCurveNode::${ name }", ""` ];
const stack = ( ...list ) => [ 'AnimationStack', '900, "AnimStack::Take 001", ""', properties( ...list ) ];
const animationLayer = [ 'AnimationLayer', '901, "AnimLayer::Base", ""' ];

function details( o ) {

	const { originalName = null, unitScaleFactor = null } = o.userData;
	const out = { userData: [ originalName, unitScaleFactor ], matrixWorld: numbers( o.matrixWorld.elements ) };
	if ( o.isPerspectiveCamera ) out.camera = numbers( [ o.fov, o.aspect, o.near, o.far ] );
	if ( o.isLight ) out.light = light( o );
	if ( o.material ) {

		const materials = [ o.material ].flat();
		out.materials = materials.map( material );
		out.displacement = materials.map( ( m ) => m.displacementMap ? [ texture( m.displacementMap ), number( m.displacementScale ) ] : null );

	}

	if ( o.morphTargetDictionary ) out.morphTargets = o.morphTargetDictionary;
	if ( o.isSkinnedMesh ) out.skin = skin( o );
	return out;

}

export const cases = async ( { addon, three } ) => {

	// FBXLoader keeps its layer scratch array at module scope. Isolate each file.
	let instance = 0;
	const parse = async ( data, options ) => {

		const { FBXLoader } = await addon( 'loaders/FBXLoader.js', `?case=${ instance ++ }` );

		// The page a camera without an aspect ratio takes it from.
		globalThis.window = { innerWidth: 1, innerHeight: 1 };
		const result = recordRequests( three, () => Object.assign( new FBXLoader(), options ).parse( data, 'base/' ) );
		result.traverse( ( { material } ) => {

			for ( const m of material ? [ material ].flat() : [] ) {

				// The port's materials have the names it gives them only.
				if ( m.name !== '__DEFAULT' ) m.name = '';
				// What is embedded is decoded rather than asked for.
				for ( const map of Object.values( m ) ) if ( map?.isTexture && typeof map.requested === 'object' ) delete map.requested;

			}

		} );
		const nodes = [];
		result.traverse( ( node ) => nodes.push( details( node ) ) );
		return { scene: object( result ), nodes, animations: result.animations.map( clip ) };

	};

	const asset = ( name ) => ( { name, asset: `models/fbx/${ name }.fbx`, parse } );
	const text = ( name, input, options ) => ( { name, input, options, parse } );

	const transform = ( ...list ) => scene(
		[
			model( 1, 'parent', 'Null', vector( 'Lcl Translation', 1, 2, 3 ), vector( 'Lcl Rotation', 10, 20, 30 ), vector( 'Lcl Scaling', 1, 2, 3 ) ),
			model( 2, 'child', 'Null', vector( 'Lcl Translation', 4, 5, 6 ), vector( 'Lcl Rotation', 40, 50, 60 ), vector( 'Lcl Scaling', 2, 1, 0.5 ), ...list ),
			model( 3, 'other', 'Null' ),
		],
		[ oo( 1, 0 ), oo( 2, 1 ), oo( 3, 0 ) ] );
	const oneMesh = ( content, nodes = [], links = [] ) => scene(
		[ mesh( 10, ...content ), model( 1, 'm', 'Mesh' ), ...nodes ], [ oo( 1, 0 ), oo( 10, 1 ), ...links ] );
	const withMaterial = ( ...list ) => oneMesh( shape, [ materialNode( 20, 'mat', 'Phong', ...list ) ], [ oo( 20, 1 ) ] );
	const attributed = ( type, ...list ) => scene(
		[ model( 1, 'a', type, vector( 'Lcl Translation', 1, 0, 0 ) ), attribute( 2, type, ...list ), model( 3, 'b', 'Null', vector( 'Lcl Translation', 5, 1, 2 ) ) ],
		[ oo( 1, 0 ), oo( 3, 0 ), oo( 2, 1 ) ] );
	const lookingAt = ( type ) => scene(
		[ model( 1, 'a', type, P( 'LookAtProperty', 'object' ) ), attribute( 2, type, P( 'LightType', 'enum', 2 ) ), model( 3, 'b', 'Null', vector( 'Lcl Translation', 5, 1, 2 ) ) ],
		[ oo( 1, 0 ), oo( 3, 0 ), oo( 2, 1 ), op( 3, 1, 'LookAtProperty' ) ] );
	const nurbs = ( form, order, knots ) => scene(
		[
			[ 'Geometry', '10, "Geometry::c", "NurbsCurve"', `Order: ${ order }`, `Form: "${ form }"`,
				numbersNode( 'Points', [ 0, 0, 0, 1, 1, 2, 0, 0.5, 3, 1, 1, 1, 4, - 1, 0, 2 ] ), numbersNode( 'KnotVector', knots ) ],
			model( 1, 'c', 'NurbsCurve' ),
		],
		[ oo( 1, 0 ), oo( 10, 1 ) ] );
	const animated = ( options, target, nodes, links, times ) => text( options.name, scene(
		[ target, ...nodes, stack( ...( times || [] ) ), animationLayer ],
		[ oo( 1, 0 ), oo( 901, 900 ), ...links ] ), options.options );
	const turning = ( name, angles, list = [], times, options ) => animated( { name, options },
		model( 1, 'spin ner', 'Null', vector( 'Lcl Rotation', 5, 6, 7 ), ...list ),
		[ curveNode( 30, 'R' ), curve( 31, [ 0, 1, 2 ], angles ), curve( 32, [ 0.5, 1 ], [ 10, 20 ] ) ],
		[ oo( 30, 901 ), op( 30, 1, 'Lcl Rotation' ), op( 31, 30, 'd|X' ), op( 32, 30, 'd|Y' ) ], times );
	const cluster = ( id, indices, weights, x ) => [ 'Deformer', `${ id }, "SubDeformer::", "Cluster"`,
		numbersNode( 'Indexes', indices ), numbersNode( 'Weights', weights ), numbersNode( 'TransformLink', [ 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, 0, 0, 1 ] ) ];
	const pose = ( ...nodes ) => [ 'Pose', '80, "Pose::p", "BindPose"', `NbPoseNodes: ${ nodes.length }`,
		...nodes.map( ( [ id, y ] ) => [ 'PoseNode', '', `Node: ${ id }`, numbersNode( 'Matrix', [ 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, y, 0, 1 ] ) ] ) ];
	const skinned = scene(
		[
			mesh( 10, ...shape ), mesh( 11, ...shape ),
			model( 1, 'a', 'Mesh', vector( 'Lcl Translation', 0, 3, 0 ) ), model( 2, 'b', 'Mesh' ),
			model( 3, 'hip', 'LimbNode', vector( 'Lcl Translation', 0, 1, 0 ) ), model( 4, 'knee', 'LimbNode' ), model( 5, 'tip', 'LimbNode' ),
			[ 'Deformer', '50, "Deformer::", "Skin"' ], [ 'Deformer', '51, "Deformer::", "Skin"' ],
			cluster( 60, [ 0, 1, 2, 3 ], [ 1, 0.5, 0.25, 0 ], 1 ), cluster( 61, [ 1, 2 ], [ 0.5, 0.25 ], 2 ),
			cluster( 62, [ 2, 5 ], [ 0.3, 1 ], 3 ), cluster( 63, [ 2 ], [ 0.4 ], 4 ), cluster( 64, [ 2 ], [ 0.1 ], 5 ),
			pose( [ 3, 7 ], [ 5, 9 ] ),
		],
		[
			oo( 1, 0 ), oo( 2, 0 ), oo( 10, 1 ), oo( 11, 2 ), oo( 3, 0 ), oo( 4, 3 ), oo( 5, 4 ),
			oo( 50, 10 ), oo( 51, 11 ), oo( 60, 50 ), oo( 61, 50 ), oo( 62, 50 ), oo( 63, 50 ), oo( 64, 50 ),
			// `hip` is a bone of both.
			oo( 3, 60 ), oo( 4, 61 ), oo( 4, 62 ), oo( 4, 63 ), oo( 4, 64 ),
		] );
	const morphed = scene(
		[
			mesh( 10, ...shape ),
			[ 'Geometry', '12, "Geometry::Up", "Shape"', numbersNode( 'Indexes', [ 1, 4 ] ), numbersNode( 'Vertices', [ 0, 0, 1, 0, 0.5, 0 ] ) ],
			model( 1, 'face', 'Mesh', vector( 'GeometricTranslation', 1, 2, 3 ), vector( 'GeometricRotation', 0, 90, 0 ), vector( 'GeometricScaling', 1, 2, 1 ) ),
			[ 'Deformer', '50, "Deformer::", "BlendShape"' ],
			[ 'Deformer', '60, "SubDeformer::smile", "BlendShapeChannel"', 'DeformPercent: 0', numbersNode( 'FullWeights', [ 100 ] ) ],
			curveNode( 30, 'DeformPercent' ), curve( 31, [ 0, 0.5 ], [ 0, 100 ] ),
			stack(), animationLayer,
		],
		[
			oo( 1, 0 ), oo( 10, 1 ), oo( 50, 10 ), oo( 60, 50 ), oo( 12, 60 ), oo( 901, 900 ),
			oo( 30, 901 ), op( 30, 60, 'DeformPercent' ), op( 31, 30, 'd|DeformPercent' ),
		] );
	const PIXEL = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP438AAAAQBAYDFKhhdAAAAAElFTkSuQmCC';
	const video = ( id, name, ...content ) => [ 'Video', `${ id }, "Video::v", "Clip"`, `RelativeFilename: "${ name }"`, ...content ];
	const textureNode = ( id, ...list ) => [ 'Texture', `${ id }, "Texture::t", ""`, 'FileName: "x.png"', properties( ...list ) ];
	const maps = [ 'Bump', 'Maya|TEX_ao_map', 'DiffuseColor', 'DisplacementColor', 'EmissiveColor', 'NormalMap', 'SpecularColor', 'TransparentColor', 'AmbientColor' ];

	return [
		...[ 'RotationTest', 'Samba Dancing', 'archer/ArcherRi01', 'ball_anims_asc_2018', 'exampleWindow', 'mixamo', 'monkey',
			'monkey_embedded_texture', 'morph-translation', 'morph_test', 'nurbs', 'vCube', 'Head_69', 'warrior/Warrior' ].map( asset ),
		text( 'transform', transform() ),
		text( 'pivots', transform( vector( 'PreRotation', 1, 2, 3 ), vector( 'PostRotation', 4, 5, 6 ), vector( 'RotationOffset', 1, 0, 0 ), vector( 'RotationPivot', 0, 1, 0 ), vector( 'ScalingOffset', 0, 0, 1 ), vector( 'ScalingPivot', 1, 1, 0 ) ) ),
		...[ 1, 2 ].map( ( i ) => text( `inherit_type_${ i }`, transform( P( 'InheritType', 'enum', i ) ) ) ),
		...[ 0, 1, 2, 3, 4, 5, 6, 7 ].map( ( i ) => text( `rotation_order_${ i }`, transform( P( 'RotationOrder', 'enum', i ) ) ) ),
		text( 'one_group', scene( [ model( 1, 'only one', 'Null' ) ], [ oo( 1, 0 ) ], [ 'GlobalSettings', '', properties( P( 'UpAxis', 'int', 2 ), P( 'UnitScaleFactor', 'double', 2.54 ), P( 'AmbientColor', 'ColorRGB', 0, 0, 0 ) ) ] ) ),
		text( 'ambient_light', scene( [ model( 1, 'a', 'Null' ) ], [ oo( 1, 0 ) ], [ 'GlobalSettings', '', properties( P( 'AmbientColor', 'ColorRGB', 0.5, 0.25, 0 ) ) ] ) ),
		text( 'plain_mesh', oneMesh( shape ) ),
		text( 'layers', oneMesh( [ ...shape,
			layer( 'LayerElementNormal', 'ByPolygonVertex', 'Direct', normals ),
			layer( 'LayerElementColor', 'ByVertice', 'IndexToDirect', numbersNode( 'Colors', [ 1, 0.5, 0, 1, 0, 0.25, 0.75, 1 ] ), numbersNode( 'ColorIndex', [ 0, 1, 0, 1, 0, 1, 0 ] ) ),
			layer( 'LayerElementUV', 'ByPolygonVertex', 'IndexToDirect', numbersNode( 'UV', [ 0, 0, 1, 0, 1, 1, 0, 1 ] ), numbersNode( 'UVIndex', [ 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3 ] ) ),
			layer( 'LayerElementMaterial', 'ByPolygon', 'IndexToDirect', numbersNode( 'Materials', [ 0, 1, 0 ] ) ),
		], [ materialNode( 20, 'one', 'Phong' ), materialNode( 21, 'two', 'lambert' ) ], [ oo( 20, 1 ), oo( 21, 1 ) ] ) ),
		// A layer without data for a corner reads what the last one left.
		text( 'missing_layer_data', oneMesh( [ ...shape,
			layer( 'LayerElementUV', 'ByPolygonVertex', 'IndexToDirect', numbersNode( 'UV', [ 0.5, 0.25 ] ), numbersNode( 'UVIndex', [ 0, 1 ] ) ),
		] ) ),
		text( 'all_same', oneMesh( [ ...shape,
			layer( 'LayerElementMaterial', 'AllSame', 'IndexToDirect', numbersNode( 'Materials', [ 0 ] ) ),
			layer( 'LayerElementUV', 'AllSame', 'IndexToDirect', numbersNode( 'UV', [ 0.5, 0.25 ] ), numbersNode( 'UVIndex', [ 0 ] ) ),
		] ) ),
		text( 'groups_without_material', oneMesh( [ ...shape, layer( 'LayerElementMaterial', 'ByPolygon', 'IndexToDirect', numbersNode( 'Materials', [ 5, 1, - 1 ] ) ) ],
			[ materialNode( 20, 'one', 'Phong' ), materialNode( 21, 'two', 'Phong' ) ], [ oo( 20, 1 ), oo( 21, 1 ) ] ) ),
		text( 'unfinished_polygon', oneMesh( [ vertices, numbersNode( 'PolygonVertexIndex', [ 0, - 2, 0, 1, 9, - 4, 0, 1 ] ) ] ) ),
		text( 'shared_geometry', scene( [ mesh( 10, ...shape ), model( 1, 'a', 'Mesh', vector( 'GeometricTranslation', 1, 0, 0 ) ), model( 2, 'b', 'Mesh' ) ], [ oo( 1, 0 ), oo( 2, 0 ), oo( 10, 1 ), oo( 10, 2 ) ] ) ),
		text( 'material', withMaterial( P( 'DiffuseColor', 'Color', 0.5, 0.25, 1 ), P( 'EmissiveColor', 'ColorRGB', 0.1, 0.2, 0.3 ), P( 'EmissiveFactor', 'Number', 0.5 ), P( 'SpecularColor', 'Color', 0.7, 0.8, 0.9 ),
			P( 'Shininess', 'double', 12 ), P( 'ReflectionFactor', 'double', 0.3 ), P( 'BumpFactor', 'double', 2 ), P( 'TransparencyFactor', 'Number', 0.25 ) ) ),
		text( 'opacity', withMaterial( P( 'TransparencyFactor', 'Number', 1 ), P( 'Opacity', 'double', 0.5 ) ) ),
		text( 'fully_transparent', withMaterial( P( 'TransparencyFactor', 'Number', 1 ) ) ),
		text( 'other_shading_model', oneMesh( shape, [ materialNode( 20, 'mat', 'unknown' ) ], [ oo( 20, 1 ) ] ) ),
		text( 'maps', oneMesh( shape,
			[ materialNode( 20, 'mat', 'phong' ), textureNode( 40, P( 'WrapModeU', 'enum', 1 ), vector( 'Translation', 0.5, 0.25, 0 ), vector( 'Scaling', 2, 3, 1 ) ), video( 41, 'dir\\\\image.png' ) ],
			[ oo( 20, 1 ), ...maps.map( ( name ) => op( 40, 20, name ) ), oo( 41, 40 ) ] ) ),
		text( 'displacement', oneMesh( shape,
			[ materialNode( 20, 'mat', 'lambert', P( 'DisplacementFactor', 'double', 2.5 ) ), textureNode( 40, vector( 'Scaling', 2, 3, 1 ) ), video( 41, 'height.png' ) ],
			[ oo( 20, 1 ), op( 40, 20, 'DisplacementColor' ), oo( 41, 40 ) ] ) ),
		text( 'embedded_image', oneMesh( shape,
			[ materialNode( 20, 'mat', 'phong' ), textureNode( 40 ), video( 41, 'image.PNG', 'Content: ,', `\t"${ PIXEL }",` ) ],
			[ oo( 20, 1 ), op( 40, 20, 'DiffuseColor' ), oo( 41, 40 ) ] ) ),
		// Of a type three does not know, so without an image.
		text( 'embedded_unknown_type', oneMesh( shape,
			[ materialNode( 20, 'mat', 'phong' ), textureNode( 40 ), video( 41, 'image.gif', 'Content: ,', `\t"${ PIXEL }",` ) ],
			[ oo( 20, 1 ), op( 40, 20, 'DiffuseColor' ), oo( 41, 40 ) ] ) ),
		text( 'layered_texture', oneMesh( shape,
			[ materialNode( 20, 'mat', 'phong' ), textureNode( 40 ), video( 41, 'image.jpg' ), [ 'LayeredTexture', '42, "LayeredTexture::l", ""' ] ],
			[ oo( 20, 1 ), op( 42, 20, 'DiffuseColor' ), oo( 40, 42 ), oo( 41, 40 ) ] ) ),
		text( 'texture_without_image', oneMesh( shape, [ materialNode( 20, 'mat', 'phong' ), textureNode( 40 ) ], [ oo( 20, 1 ), op( 40, 20, 'TransparentColor' ) ] ) ),
		text( 'camera', attributed( 'Camera', P( 'FieldOfView', 'FieldOfView', 30 ), P( 'NearPlane', 'double', 10 ), P( 'FarPlane', 'double', 4000 ), P( 'AspectWidth', 'double', 320 ), P( 'AspectHeight', 'double', 200 ) ) ),
		text( 'camera_focal_length', attributed( 'Camera', P( 'FocalLength', 'Number', 50 ) ) ),
		text( 'orthographic_camera', attributed( 'Camera', P( 'CameraProjectionType', 'enum', 1 ) ) ),
		text( 'camera_without_attribute', scene( [ model( 1, 'a', 'Camera' ), model( 2, 'b', 'Light' ) ], [ oo( 1, 0 ), oo( 2, 0 ) ] ) ),
		text( 'point_light', attributed( 'Light', P( 'Color', 'Color', 1, 0.5, 0 ), P( 'Intensity', 'Number', 250 ), P( 'FarAttenuationEnd', 'double', 40 ), P( 'CastShadows', 'bool', 1 ) ) ),
		text( 'directional_light', attributed( 'Light', P( 'LightType', 'enum', 1 ), P( 'CastLightOnObject', 'bool', 0 ) ) ),
		text( 'spot_light', attributed( 'Light', P( 'LightType', 'enum', 2 ), P( 'OuterAngle', 'Number', 45 ), P( 'InnerAngle', 'Number', 30 ), P( 'FarAttenuationEnd', 'double', 40 ), P( 'EnableFarAttenuation', 'bool', 0 ) ) ),
		text( 'spot_light_inner_angle', attributed( 'Light', P( 'LightType', 'enum', 2 ), P( 'InnerAngle', 'Number', 30 ) ) ),
		text( 'other_light', attributed( 'Light', P( 'LightType', 'enum', 3 ), P( 'FarAttenuationEnd', 'double', 40 ) ) ),
		text( 'look_at', lookingAt( 'Null' ) ),
		text( 'light_look_at', lookingAt( 'Light' ) ),
		text( 'curve_open', nurbs( 'Open', 3, [ 0, 0, 0, 1, 2, 2, 2 ] ) ),
		text( 'curve_closed', nurbs( 'Closed', 3, [ 0, 0, 0, 1, 2, 3, 3, 3 ] ) ),
		text( 'curve_periodic', nurbs( 'Periodic', 3, [ - 2, - 1, 0, 1, 2, 3, 4, 5, 6 ] ) ),
		text( 'curve_without_order', nurbs( 'Open', '', [ 0, 0, 1, 1 ] ) ),
		text( 'skin', skinned ),
		text( 'shared_bone', skinned.replace( 'C: "OO",3,60', 'C: "OO",3,60\n\tC: "OO",3,65' )
			.replace( '\tDeformer: 60,', `${ write( [ cluster( 65, [ 0 ], [ 1 ], 6 ) ], '\t' ) }\tDeformer: 60,` )
			.replace( 'C: "OO",60,50', 'C: "OO",60,50\n\tC: "OO",65,51' ) ),
		text( 'morph_target', morphed ),
		turning( 'rotation_track', [ 0, 90, 170 ] ),
		turning( 'full_turns', [ 0, 360, - 400 ], [ P( 'RotationOrder', 'enum', 4 ), vector( 'PreRotation', 10, 0, 0 ), vector( 'PostRotation', 0, 20, 0 ) ] ),
		turning( 'untrimmed', [ 0, 90, 170 ], [], [ P( 'LocalStart', 'KTime', seconds( 0.5 ) ), P( 'LocalStop', 'KTime', seconds( 1 ) ) ] ),
		turning( 'trimmed', [ 0, 90, 170 ], [], [ P( 'LocalStart', 'KTime', seconds( 0.5 ) ), P( 'LocalStop', 'KTime', seconds( 1 ) ) ], { trimAnimationClips: true } ),
		animated( { name: 'position_and_scale' }, model( 1, 'mover', 'Null', vector( 'Lcl Translation', 1, 2, 3 ), vector( 'Lcl Scaling', 2, 2, 2 ) ),
			[ curveNode( 30, 'T' ), curve( 31, [ 0, 1 ], [ 4, 5 ] ), curve( 32, [ 0.5 ], [ 6 ] ), curveNode( 33, 'S' ), curve( 34, [ 1, 2 ], [ 7, 8 ] ) ],
			[ oo( 30, 901 ), op( 30, 1, 'Lcl Translation' ), op( 31, 30, 'd|X' ), op( 32, 30, 'd|Z' ), oo( 33, 901 ), op( 33, 1, 'Lcl Scaling' ), op( 34, 33, 'd|Y' ) ] ),
		// r188 skips the curves of what it does not animate.
		animated( { name: 'other_curves' }, model( 1, 'mover', 'Null' ),
			[ curveNode( 30, 'Visibility' ), curve( 31, [ 0, 1 ], [ 0, 1 ] ), curveNode( 33, 'T' ), curve( 34, [ 1, 2 ], [ 7, 8 ] ) ],
			[ oo( 30, 901 ), op( 30, 1, 'Visibility' ), op( 31, 30, 'd|X' ), oo( 33, 901 ), op( 33, 1, 'Lcl Translation' ), op( 34, 33, 'd|Y' ) ] ),
		text( 'joined_lines', oneMesh( shape ).replace( '0,1,0,2,0,0.5,', '0,1,0,2,0,0.5,\n' ) ),
		text( 'crlf', oneMesh( shape ).replaceAll( '\n', '\r\n' ) ),
		text( 'mesh_without_geometry', scene( [ model( 1, 'a', 'Mesh' ) ], [ oo( 1, 0 ) ] ) ),
		text( 'unconnected_model', scene( [ model( 1, 'a', 'Null' ), model( 2, 'b', 'Null' ) ], [ oo( 1, 0 ) ] ) ),
		text( 'text_version', oneMesh( shape ).replace( '7400', '6100' ) ),
		text( 'no_version', oneMesh( shape ).replace( 'FBXVersion', 'Version' ) ),
		text( 'not_fbx', 'Kaydara' ),
		text( 'no_objects', file() ),
		{ name: 'binary_version', input: Buffer.concat( [ Buffer.from( 'Kaydara FBX Binary  \0\x1a\0' ), Buffer.from( [ 0xd4, 0x17, 0, 0 ] ) ] ), parse },
		{ name: 'binary_cut_short', input: Buffer.concat( [ Buffer.from( 'Kaydara FBX Binary  \0\x1a\0' ), Buffer.from( [ 0xe8, 0x1c, 0, 0 ] ), Buffer.alloc( 200, 1 ) ] ), parse },
		text( 'empty', '' ),
	];

};
