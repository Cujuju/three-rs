import { f32, geometry, number, numbers, object } from '../describe.mjs';
import { material, recordRequests } from '../materials.mjs';
import { light, skin } from '../nodes.mjs';

export const browser = true;

const file = ( content, { asset = '<unit name="meter" meter="1"/><up_axis>Y_UP</up_axis>', scene = '<instance_visual_scene url="#scene"/>' } = {} ) =>
	`<?xml version="1.0" encoding="utf-8"?><COLLADA xmlns="http://www.collada.org/2005/11/COLLADASchema" version="1.4.1"><asset>${ asset }</asset>${ content }<scene>${ scene }</scene></COLLADA>`;
const library = ( name, ...content ) => `<library_${ name }>${ content.join( '' ) }</library_${ name }>`;
const scene = ( ...nodes ) => library( 'visual_scenes', `<visual_scene id="scene" name="the scene">${ nodes.join( '' ) }</visual_scene>` );
const node = ( id, content = '', attributes = '' ) => `<node id="${ id }" name="${ id }" ${ attributes }>${ content }</node>`;

const source = ( id, stride, values, type = 'float' ) => {

	const array = type === 'float' ? 'float_array' : 'Name_array';
	return `<source id="${ id }"><${ array } id="${ id }-array" count="${ values.length }">${ values.join( ' ' ) }</${ array }><technique_common><accessor source="#${ id }-array" count="${ values.length / stride }" stride="${ stride }"/></technique_common></source>`;

};
const input = ( semantic, id, rest = '' ) => `<input semantic="${ semantic }" source="#${ id }" ${ rest }/>`;
const POSITIONS = source( 'p', 3, [ 0, 0, 0, 2, 0, 0, 2, 2, 0, 1, 0.5, 0, 0, 2, 0, 3, 1, 0.1 ] );
const SOURCES = [
	POSITIONS,
	source( 'n', 3, [ 0, 0, 1, 0, 1, 0, 1, 0, 0 ] ),
	source( 't', 2, [ 0, 0, 1, 0, 1, 1, 0.1, 0.9 ] ),
	source( 'c', 3, [ 1, 0, 0, 0, 0.5, 0, 0.2, 0.3, 0.4 ] ),
	source( 'c4', 4, [ 1, 0, 0, 0.5, 0, 0.5, 0, 1 ] ),
].join( '' );
const VERTICES = `<vertices id="v">${ input( 'POSITION', 'p' ) }</vertices>`;
const mesh = ( primitives, vertices = VERTICES, id = 'g' ) => `<geometry id="${ id }" name="${ id }"><mesh>${ SOURCES }${ vertices }${ primitives }</mesh></geometry>`;
const VERTEX = input( 'VERTEX', 'v', 'offset="0"' );
const p = ( ...values ) => `<p>${ values.join( ' ' ) }</p>`;
const primitive = ( name, count, content, attributes = '' ) => `<${ name } count="${ count }" ${ attributes }>${ content }</${ name }>`;
const TRIANGLE = primitive( 'triangles', 1, VERTEX + p( 0, 1, 2 ), 'material="m"' );
const bind = ( symbol, target ) => `<bind_material><technique_common><instance_material symbol="${ symbol }" target="#${ target }"/></technique_common></bind_material>`;
const shape = ( primitives, vertices ) => file( library( 'geometries', mesh( primitives, vertices ) ) + scene( node( 'a', '<instance_geometry url="#g"/>' ) ) );

const effect = ( content, params = '', extra = '' ) => `<effect id="e"><profile_COMMON>${ params }<technique sid="common">${ content }${ extra }</technique></profile_COMMON></effect>`;
const IMAGES = library( 'images', '<image id="i"><init_from>a b.png</init_from></image><image id="j"><init_from>b.jpg</init_from></image>' );
const PARAMS = '<newparam sid="s"><surface type="2D"><init_from>i</init_from></surface></newparam><newparam sid="t"><sampler2D><source>s</source></sampler2D></newparam>';
const color = ( name, ...values ) => `<${ name }><color>${ values.join( ' ' ) }</color></${ name }>`;
const float = ( name, value ) => `<${ name }><float>${ value }</float></${ name }>`;
const map = ( name, id = 't', extra = '' ) => `<${ name }><texture texture="${ id }" texcoord="UV">${ extra }</texture></${ name }>`;
const technique = ( content ) => `<extra><technique profile="MAYA">${ content }</technique></extra>`;
const shaded = ( content, params = PARAMS, extra = '', primitives = TRIANGLE ) => file(
	IMAGES + library( 'effects', effect( content, params, extra ) ) + library( 'materials', '<material id="mat" name="matte"><instance_effect url="#e"/></material>' )
	+ library( 'geometries', mesh( primitives ) ) + scene( node( 'a', `<instance_geometry url="#g">${ bind( 'm', 'mat' ) }</instance_geometry>` ) ) );

const optics = ( kind, content ) => `<camera id="cam" name="eye"><optics><technique_common><${ kind }>${ content }</${ kind }></technique_common></optics></camera>`;
const viewed = ( ...content ) => file( library( 'cameras', optics( ...content ) ) + scene( node( 'a', '<translate>1 2 3</translate><instance_camera url="#cam"/>' ), node( 'b', '<instance_camera url="#none"/>' ) ) );
const lamp = ( kind, content ) => file( library( 'lights', `<light id="l"><technique_common><${ kind }>${ content }</${ kind }></technique_common></light>` ) + scene( node( 'a', '<instance_light url="#l"/>' ), node( 'b', '<instance_light url="#none"/>' ) ) );

const sampler = ( id, target, times, stride, values, { interpolation, tangents = [], tangentStride = 2 } = {} ) => [
	source( `${ id }-in`, 1, times ),
	source( `${ id }-out`, stride, values ),
	interpolation ? source( `${ id }-kind`, 1, times.map( ( _, i ) => [ interpolation ].flat()[ i % [ interpolation ].flat().length ] ), 'name' ) : '',
	...tangents.map( ( list, i ) => source( `${ id }-tangent${ i }`, tangentStride, list ) ),
	`<sampler id="${ id }">${ input( 'INPUT', `${ id }-in` ) }${ input( 'OUTPUT', `${ id }-out` ) }${ interpolation ? input( 'INTERPOLATION', `${ id }-kind` ) : '' }${ tangents.map( ( _, i ) => input( [ 'IN_TANGENT', 'OUT_TANGENT' ][ i ], `${ id }-tangent${ i }` ) ).join( '' ) }</sampler>`,
	`<channel source="#${ id }" target="${ target }"/>`,
].join( '' );
const animation = ( id, ...content ) => `<animation id="${ id }">${ content.join( '' ) }</animation>`;
const TRANSFORMS = '<translate sid="move">1 2 3</translate><rotate sid="turnZ">0 0 1 10</rotate><rotate sid="turnX">1 0 0 20</rotate><scale sid="size">1 2 1</scale>';
const moved = ( channels, transforms = TRANSFORMS, rest = '' ) => file( library( 'animations', animation( 'one', ...channels ) ) + rest + scene( node( 'a', transforms ), node( 'b' ) ) );
const MATRIX = '<matrix sid="m">0 -1 0 1 1 0 0 2 0 0 1 3 0 0 0 1</matrix>';
const matrices = [ 1, 0, 0, 1, 0, 1, 0, 2, 0, 0, 1, 3, 0, 0, 0, 1, 0, 0, 2, 4, 0, 1, 0, 5, - 1, 0, 0, 6, 0, 0, 0, 1 ];
const PIVOTED = '<translate sid="translate">1 2 3</translate><translate sid="rotatePivotTranslation">0 0 1</translate><translate sid="rotatePivot">1 0 0</translate><rotate sid="rotateY">0 1 0 30</rotate><translate sid="rotatePivotInverse">-1 0 0</translate><scale sid="scale">1 2 3</scale><matrix sid="shear">1 0 0 5 0 1 0 0 0 0 1 0 0 0 0 1</matrix>';

const identity = [ 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1 ];
const at = ( x ) => identity.map( ( v, i ) => i === 3 ? x : v );
const controller = ( { names = [ 'hip', 'knee' ], weights = '<vcount>1 2 5 1 0 1</vcount><v>0 0 0 1 1 2 0 0 1 1 0 2 1 3 0 4 1 0 -1 1</v>', bindShape = `<bind_shape_matrix>${ at( 2 ).join( ' ' ) }</bind_shape_matrix>` } = {} ) => library( 'controllers', `<controller id="skin"><skin source="#g">${ bindShape }${ source( 'names', 1, names, 'name' ) }${ source( 'inverses', 16, names.flatMap( ( _, i ) => at( - i - 1 ) ) ) }${ source( 'w', 1, [ 1, 0.5, 0.25, 0.1, 0.7 ] ) }<joints>${ input( 'JOINT', 'names' ) }${ input( 'INV_BIND_MATRIX', 'inverses' ) }</joints><vertex_weights count="6">${ input( 'JOINT', 'names', 'offset="0"' ) }${ input( 'WEIGHT', 'w', 'offset="1"' ) }${ weights }</vertex_weights></skin></controller>` );
const bone = ( id, content = '' ) => node( id, `<translate>0 1 0</translate>${ content }`, `sid="${ id }" type="JOINT"` );
const BONES = bone( 'hip', bone( 'tail' ) + bone( 'knee' ) );
const skinned = ( data, skeleton = '<skeleton>#hip</skeleton>', bones = BONES ) => file( library( 'geometries', mesh( TRIANGLE ) ) + controller( data ) + scene( bones, node( 'a', `<instance_controller url="#skin">${ skeleton }${ bind( 'none', 'none' ) }</instance_controller>` ) ) );

const axis = ( kind, sid, direction, min, max ) => `<${ kind } sid="${ sid }" name="${ sid }"><axis>${ direction }</axis><limits><min>${ min }</min><max>${ max }</max></limits></${ kind }>`;
const bindJoint = ( target, joint ) => `<bind_joint_axis target="${ target }"><axis><param>kscene_kmodel_inst_${ joint }_axis0</param></axis></bind_joint_axis>`;
const KINEMATICS = library( 'joints', `<joint id="shared">${ axis( 'prismatic', 'axis0', '0 1 0', - 2, 2 ) }</joint>` )
	+ library( 'kinematics_models', `<kinematics_model id="k" name="arm"><technique_common><joint sid="joint_1">${ axis( 'revolute', 'axis0', '0 0 1', - 90, 45 ) }</joint><instance_joint sid="joint_2" url="#shared"/><joint sid="joint_3">${ axis( 'revolute', 'axis0', '1 0 0', 5, 5 ) }</joint></technique_common></kinematics_model>` )
	+ library( 'kinematics_scenes', '<kinematics_scene id="ks"/>' );
const jointed = ( joints = [ 1, 2, 3 ] ) => file( KINEMATICS + scene( node( 'a', '<translate sid="base">1 0 0</translate><rotate sid="joint_1_axis0">0 0 1 0</rotate><scale>1 2 1</scale>' ), node( 'b', '<translate sid="joint_2_axis0">0 0 0</translate>' ), node( 'c', '<rotate sid="joint_3_axis0">1 0 0 5</rotate>' ) ), {
	scene: `<instance_visual_scene url="#scene"/><instance_kinematics_scene url="#ks">${ joints.map( ( i ) => bindJoint( `${ 'abc'[ i - 1 ] }/joint_${ i }_axis0`, `joint_${ i }` ) ).join( '' ) }</instance_kinematics_scene>`,
} );

const triangles = ( inputs, ...values ) => primitive( 'triangles', values.length / inputs.length / 3, inputs.join( '' ) + p( ...values ) );
const FILES = {
	empty_scene: file( scene() ),
	z_up: file( scene( node( 'a' ) ), { asset: '<unit name="inch" meter="0.0254"/><up_axis>Z_UP</up_axis>' } ),
	no_unit: file( scene( node( 'a' ) ), { asset: '' } ),

	triangles: shape( primitive( 'triangles', 2, VERTEX + input( 'NORMAL', 'n', 'offset="1"' ) + input( 'TEXCOORD', 't', 'offset="2" set="0"' ) + p( 0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 2, 2, 4, 0, 3, 0, 1, 1 ) ) ),
	vertex_inputs: shape( TRIANGLE, `<vertices id="v">${ input( 'POSITION', 'p' ) }${ input( 'NORMAL', 'n' ) }${ input( 'TEXCOORD', 't' ) }${ input( 'COLOR', 'c' ) }</vertices>` ),
	second_uvs: shape( triangles( [ VERTEX, input( 'TEXCOORD', 't', 'offset="1" set="0"' ), input( 'TEXCOORD', 't', 'offset="2" set="1"' ) ], 0, 0, 3, 1, 1, 2, 2, 2, 1 ) ),
	colors: shape( triangles( [ VERTEX, input( 'COLOR', 'c', 'offset="1"' ) ], 0, 0, 1, 1, 2, 2 ) ),
	colors_with_alpha: shape( triangles( [ VERTEX, input( 'COLOR', 'c4', 'offset="1"' ) ], 0, 0, 1, 1, 2, 1 ) ),
	polylist: shape( primitive( 'polylist', 3, VERTEX + input( 'TEXCOORD', 't', 'offset="1"' ) + '<vcount>3 4 5</vcount>' + p( 0, 0, 1, 1, 2, 2, 0, 0, 1, 1, 2, 2, 4, 3, 0, 0, 1, 1, 5, 0, 2, 2, 3, 3 ) ) ),
	polygons: shape( primitive( 'polygons', 2, VERTEX + p( 0, 1, 2, 3, 4 ) + p( 0, 1, 2 ) ) ),
	polygon_by_position: shape( primitive( 'polylist', 1, input( 'TEXCOORD', 't', 'offset="0"' ) + input( 'VERTEX', 'v', 'offset="1"' ) + '<vcount>5</vcount>' + p( 0, 0, 1, 1, 2, 2, 3, 3, 0, 4 ) ) ),
	two_materials: shape( TRIANGLE + primitive( 'triangles', 1, VERTEX + p( 1, 2, 4 ), 'material="other"' ) + primitive( 'polylist', 1, VERTEX + '<vcount>4</vcount>' + p( 0, 1, 2, 4 ), 'material="m"' ) ),
	uvs_in_one_of_two: shape( triangles( [ VERTEX ], 0, 1, 2 ) + triangles( [ VERTEX, input( 'TEXCOORD', 't', 'offset="1"' ) ], 0, 0, 1, 1, 2, 2 ) ),
	lines: shape( primitive( 'lines', 2, VERTEX + p( 0, 1, 1, 2 ) ) + primitive( 'linestrips', 2, VERTEX + p( 0, 1, 2 ) + p( 3, 4, 5 ) ) ),
	other_primitives: shape( primitive( 'tristrips', 1, VERTEX + p( 0, 1, 2, 3 ) ) + TRIANGLE ),
	no_primitives: shape( '' ),
	index_past_the_vertices: shape( primitive( 'triangles', 1, VERTEX + p( 0, 1, 99 ) ) ),
	no_mesh: file( library( 'geometries', '<geometry id="g"><spline/></geometry>' ) + scene( node( 'a', '<instance_geometry url="#g"/>' ) ) ),

	phong: shaded( `<phong>${ color( 'emission', 0.1, 0.2, 0.3, 1 ) }${ color( 'ambient', 1, 1, 1, 1 ) }${ color( 'diffuse', 0.5, 0.6, 0.7, 1 ) }${ color( 'specular', 0.2, 0.1, 0, 1 ) }${ float( 'shininess', 12.5 ) }</phong>` ),
	blinn: shaded( `<blinn>${ color( 'diffuse', 0.5, 0.6, 0.7, 1 ) }${ float( 'shininess', 0 ) }</blinn>` ),
	lambert: shaded( `<lambert>${ map( 'emission' ) }${ map( 'diffuse' ) }</lambert>` ),
	constant: shaded( `<constant>${ color( 'emission', 1, 0, 0.5, 1 ) }${ map( 'diffuse' ) }</constant>` ),
	maps: shaded( `<phong>${ map( 'emission' ) }${ map( 'ambient' ) }${ map( 'diffuse' ) }${ map( 'specular' ) }${ map( 'bump' ) }</phong>` ),
	bump: shaded( `<phong>${ map( 'diffuse' ) }</phong>`, PARAMS, technique( `<bump bumptype="NORMALMAP"><texture texture="t" texcoord="UV"/></bump>` ) ),
	texture_transform: shaded( `<phong>${ map( 'diffuse', 't', technique( '<wrapU>TRUE</wrapU><wrapV>0</wrapV><repeatU>2</repeatU><repeatV>3</repeatV><offsetU>0.25</offsetU><offsetV>0</offsetV>' ) ) }</phong>` ),
	texture_wrap_only: shaded( `<phong>${ map( 'diffuse', 't', technique( '<wrapU>1</wrapU><wrapV>x</wrapV>' ) ) }</phong>` ),
	texture_without_sampler: shaded( `<phong>${ map( 'diffuse', 'j' ) }</phong>` ),
	texture_without_image: shaded( `<phong>${ map( 'diffuse', 'none' ) }</phong>` ),
	image_not_in_the_library: shaded( `<phong>${ map( 'diffuse' ) }</phong>`, PARAMS.replace( '>i<', '>x<' ) ),
	double_sided: shaded( `<phong>${ color( 'diffuse', 1, 1, 1, 1 ) }</phong>`, '', technique( '<double_sided>1</double_sided>' ) ),
	transparency: shaded( `<phong>${ float( 'transparency', 0.25 ) }</phong>` ),
	...Object.fromEntries( [ 'A_ONE', 'RGB_ZERO', 'A_ZERO', 'RGB_ONE', 'other' ].map( ( mode ) => [ `opaque_${ mode }`, shaded( `<phong><transparent opaque="${ mode }"><color>0.1 0.2 0.3 0.4</color></transparent>${ float( 'transparency', 0.6 ) }</phong>` ) ] ) ),
	transparent_alone: shaded( '<phong><transparent><color>0.1 0.2 0.3 0.4</color></transparent></phong>' ),
	transparent_map: shaded( `<phong>${ map( 'transparent' ) }${ map( 'diffuse' ) }</phong>` ),
	line_material: shaded( `<phong>${ color( 'diffuse', 0.5, 0.6, 0.7, 1 ) }${ float( 'transparency', 0.5 ) }</phong>`, '', '', primitive( 'lines', 1, VERTEX + p( 0, 1 ), 'material="m"' ) ),
	no_technique: shaded( '' ),
	missing_effect: shaded( '<phong/>' ).replace( 'url="#e"', 'url="#x"' ),
	missing_material: shaded( '<phong/>' ).replace( 'target="#mat"', 'target="#x"' ),
	missing_symbol: shaded( '<phong/>' ).replace( 'symbol="m"', 'symbol="x"' ),

	perspective: viewed( 'perspective', '<yfov>30</yfov><aspect_ratio>1.5</aspect_ratio><znear>0.5</znear><zfar>50</zfar>' ),
	perspective_x: viewed( 'perspective', '<xfov>60</xfov><aspect_ratio>1.5</aspect_ratio>' ),
	perspective_x_alone: viewed( 'perspective', '<xfov>60</xfov>' ),
	perspective_defaults: viewed( 'perspective', '' ),
	orthographic: viewed( 'orthographic', '<xmag>4</xmag><ymag>3</ymag><znear>0.5</znear><zfar>50</zfar>' ),
	orthographic_x: viewed( 'orthographic', '<xmag>4</xmag><aspect_ratio>2</aspect_ratio>' ),
	orthographic_y: viewed( 'orthographic', '<ymag>4</ymag><aspect_ratio>2</aspect_ratio>' ),
	other_optics: viewed( 'fisheye', '' ),
	directional: lamp( 'directional', '<color>1 0.5 0.25</color>' ),
	ambient: lamp( 'ambient', '<color>0.1 0.2 0.3</color>' ),
	point: lamp( 'point', '<color>1 1 1</color><quadratic_attenuation>0.04</quadratic_attenuation>' ),
	point_without_falloff: lamp( 'point', '<color>1 1 1</color><quadratic_attenuation>0</quadratic_attenuation>' ),
	spot: lamp( 'spot', '<color>1 1 1</color><falloff_angle>30</falloff_angle><quadratic_attenuation>0.25</quadratic_attenuation>' ),
	light_without_color: lamp( 'spot', '' ),
	other_light: lamp( 'area', '' ),

	transforms: file( scene( node( 'a', '<translate>1 2 3</translate><rotate>0 1 0 30</rotate><scale>1 2 3</scale><matrix>1 0 0 5 0 1 0 6 0 0 1 7 0 0 0 1</matrix>', 'sid="s"' ), node( 'b', '<scale>1 1 -1</scale>' ) ) ),
	instances: file( library( 'geometries', mesh( TRIANGLE ) ) + library( 'cameras', optics( 'perspective', '' ) ) + library( 'nodes', node( 'n', '<translate>1 0 0</translate><instance_geometry url="#g"/>' + node( 'inner', '<instance_camera url="#cam"/>' ) ) ) + scene( node( 'a', '<instance_node url="#n"/>' ), node( 'b', '<instance_node url="#n"/><instance_node url="#n"/>' ), node( 'c', '<instance_camera url="#cam"/>' ) ) ),
	nodes_with_one_id: file( scene( node( 'a', '<translate>1 0 0</translate>' ), node( 'a', '<translate>2 0 0</translate>' ) ) ),
	nodes_without_ids: file( scene( '<node name="x"/>', '<node name="y"><node/></node>' ) ),
	node_in_itself: file( library( 'nodes', node( 'n', '<instance_node url="#n"/>' ) ) + scene( node( 'a', '<instance_node url="#n"/>' ) ) ),
	missing_node: file( scene( node( 'a', '<instance_node url="#n"/>' ) ) ),
	missing_geometry: file( scene( node( 'a', '<instance_geometry url="#n"/>' ) ) ),
	missing_scene: file( scene( node( 'a' ) ), { scene: '<instance_visual_scene url="#x"/>' } ),
	no_scene: file( scene( node( 'a' ) ), { scene: '' } ),

	matrix_track: moved( [ sampler( 's', 'a/m', [ 0, 1 ], 16, matrices ) ], MATRIX ),
	matrix_elements: moved( [ sampler( 's', 'a/m(3)(0)', [ 0, 2 ], 1, [ 1, 5 ] ), sampler( 't', 'a/m(3)(1)', [ 1, 3 ], 1, [ 2, 8 ] ) ], MATRIX ),
	translate_track: moved( [ sampler( 's', 'a/move', [ 0, 0.3 ], 3, [ 1, 2, 3, 4, 5, 6 ] ) ] ),
	translate_members: moved( [ sampler( 's', 'a/move.X', [ 0, 1, 2 ], 1, [ 1, 5, 2 ] ), sampler( 't', 'a/move.Z', [ 0.5, 3 ], 1, [ 2, 8 ] ) ] ),
	translate_steps: moved( [ sampler( 's', 'a/move.X', [ 0, 1, 2 ], 1, [ 1, 5, 2 ], { interpolation: 'STEP' } ), sampler( 't', 'a/move.Y', [ 0.5, 3 ], 1, [ 2, 8 ], { interpolation: 'STEP' } ) ] ),
	translate_mixed: moved( [ sampler( 's', 'a/move.X', [ 0, 1, 2 ], 1, [ 1, 5, 2 ], { interpolation: [ 'STEP', 'LINEAR' ] } ), sampler( 't', 'a/move.Y', [ 0.5, 1.5 ], 1, [ 2, 8 ] ) ] ),
	translate_bezier: moved( [ sampler( 's', 'a/move.X', [ 0, 1, 2 ], 1, [ 1, 5, 2 ], { interpolation: 'BEZIER', tangents: [ [ - 0.3, 1, 0.6, 4, 1.7, 3 ], [ 0.4, 2, 1.2, 6, 2.5, 2 ] ] } ), sampler( 't', 'a/move.Y', [ 0.25, 0.5, 1.7 ], 1, [ 2, 8, 1 ] ) ] ),
	translate_bezier_values: moved( [ sampler( 's', 'a/move.X', [ 0, 1, 2 ], 1, [ 1, 5, 2 ], { interpolation: 'BEZIER', tangents: [ [ 1, 4, 3 ], [ 2, 6, 2 ] ], tangentStride: 1 } ), sampler( 't', 'a/move.Y', [ 0.25, 0.5, 1.7 ], 1, [ 2, 8, 1 ] ) ] ),
	translate_bezier_whole: moved( [ sampler( 's', 'a/move', [ 0, 1 ], 3, [ 1, 2, 3, 4, 5, 6 ], { interpolation: 'BEZIER', tangents: [ [ 0, 1, 0, 2, 0, 3, 0.6, 4, 0.7, 5, 0.8, 6 ], [ 0.3, 1.5, 0.3, 2.5, 0.3, 3, 1, 4, 1, 5, 1, 6 ] ], tangentStride: 6 } ) ] ),
	translate_bezier_short: moved( [ sampler( 's', 'a/move', [ 0, 1 ], 3, [ 1, 2, 3, 4, 5, 6 ], { interpolation: 'BEZIER', tangents: [ [ 1, 2, 3, 4, 5, 6 ], [ 1, 2, 3, 4, 5, 6 ] ], tangentStride: 3 } ) ] ),
	rotate_track: moved( [ sampler( 's', 'a/turnX.ANGLE', [ 0, 1, 2 ], 1, [ 0, 200, 400 ] ) ] ),
	rotate_two: moved( [ sampler( 's', 'a/turnX.ANGLE', [ 0, 1 ], 1, [ 0, 90 ] ), sampler( 't', 'a/turnZ.ANGLE', [ 0, 1 ], 1, [ 0, 45 ] ) ] ),
	scale_track: moved( [ sampler( 's', 'a/size.Y', [ 0, 1 ], 1, [ 2, 4 ] ) ] ),
	animation_in_animation: file( library( 'animations', animation( 'one', animation( 'two', sampler( 's', 'a/move.X', [ 0, 1 ], 1, [ 1, 5 ] ) ), sampler( 't', 'b/none', [ 0 ], 1, [ 1 ] ) ), animation( 'three', sampler( 'u', 'c/x', [ 0 ], 1, [ 0 ] ) ) ) + scene( node( 'a', TRANSFORMS ), node( 'b' ) ) ),
	clips: moved( [ sampler( 's', 'a/move.X', [ 0, 1 ], 1, [ 1, 5 ] ) ], TRANSFORMS, library( 'animation_clips', '<animation_clip id="walk" start="0.5" end="2"><instance_animation url="#one"/></animation_clip><animation_clip><instance_animation url="#one"/></animation_clip>' ) ),
	clip_without_animation: moved( [], TRANSFORMS, library( 'animation_clips', '<animation_clip id="walk"><instance_animation url="#two"/></animation_clip>' ) ),
	pivots: moved( [ sampler( 's', 'a/rotateY.ANGLE', [ 0, 1 ], 1, [ 30, 90 ] ), sampler( 't', 'a/translate.X', [ 0, 1 ], 1, [ 1, 5 ] ), sampler( 'u', 'a/scale', [ 0, 1 ], 3, [ 1, 2, 3, 2, 2, 2 ] ) ], PIVOTED ),
	pivots_at_rest: file( scene( node( 'a', PIVOTED + node( 'b' ) ) ) ),
	channel_without_sampler: moved( [ '<channel source="#x" target="a/move"/>' ] ),
	channel_without_transform: moved( [ '<channel source="#x" target="a"/>' ] ),

	skin: skinned(),
	skin_of_the_scene: skinned( {}, '<skeleton>#scene</skeleton>' ),
	skin_without_bind_shape: skinned( { bindShape: '' } ),
	skin_with_lost_joint: skinned( { names: [ 'hip', 'knee', 'gone' ] } ),
	skin_with_lost_first_joint: skinned( { names: [ 'gone', 'hip', 'knee' ] } ),
	skin_without_skeleton: skinned( {}, '' ),
	nodes_by_number: moved( [ sampler( 's', '7/move.X', [ 0, 1 ], 1, [ 1, 5 ] ), sampler( 't', '3/move.X', [ 0, 1 ], 1, [ 2, 4 ] ) ], TRANSFORMS, library( 'nodes', node( '7', TRANSFORMS ), node( '3', TRANSFORMS ) ) ),
	library_node_without_id: file( library( 'nodes', '<node name="x"><translate>1 0 0</translate></node>' ) + scene( '<node name="y"><instance_node url="#three_default_0"/></node>' ) ),
	morph: file( library( 'geometries', mesh( TRIANGLE ) ) + library( 'controllers', '<controller id="skin"><morph source="#g"/></controller>' ) + scene( node( 'a', '<instance_controller url="#skin"/>' ) ) ),
	missing_controller: file( scene( node( 'a', '<instance_controller url="#skin"/>' ) ) ),

	kinematics: [ jointed(), { joints: { joint_1: [ 30, 46, - 91 ], joint_2: [ - 1.5 ], joint_3: [ 5 ] } } ],
	kinematics_unbound: [ jointed( [ 1 ] ), { joints: { joint_1: [ - 90 ], joint_2: [ 1 ] } } ],

	not_xml: '<COLLADA><asset></COLLADA>',
	other_root: '<svg/>',
	no_asset: '<COLLADA version="1.4.1"/>',
};

function track( t, names ) {

	const [ node, ...property ] = t.name.split( '.' );
	const tangents = t.settings && [ t.settings.inTangents, t.settings.outTangents ].map( f32 );
	return {
		name: [ names.get( node ), ...property ].join( '.' ),
		type: t.ValueTypeName,
		times: f32( t.times ),
		values: f32( t.values ),
		interpolation: t.getInterpolation(),
		tangents: tangents || null,
	};

}

function details( o ) {

	const out = { matrix: numbers( o.matrix.elements ) };
	if ( o.userData.rotationAxis ) out.rotationAxis = numbers( Object.values( o.userData.rotationAxis ) );
	if ( o.isPerspectiveCamera ) out.camera = numbers( [ o.fov, o.aspect, o.near, o.far ] );
	if ( o.isOrthographicCamera ) out.camera = numbers( [ o.left, o.right, o.top, o.bottom, o.near, o.far ] );
	if ( o.isLight ) out.light = light( o );
	if ( o.material ) out.materials = [ o.material ].flat().map( ( m ) => {

		// The mesh material without lights is the line's in `three-rs`.
		const unlit = m.isMeshBasicMaterial || m.isLineBasicMaterial;
		const known = unlit ? { type: 'LineBasicMaterial', reflectivity: null } : {};
		const described = { ...material( m ), ...known, side: m.side, lightMap: Boolean( m.lightMap ), normalScale: m.normalScale ? numbers( m.normalScale ) : null };
		// Those of three's that such a material does not read.
		if ( unlit ) [ 2, 3, 4 ].forEach( ( i ) => described.maps[ i ] = null );
		return described;

	} );
	if ( o.isSkinnedMesh ) out.skin = skin( o );
	return out;

}

export function describe( collada, joints = {} ) {

	const { scene, kinematics } = collada;
	const names = new Map();
	const nodes = [];
	scene.traverse( ( node ) => {

		names.set( node.uuid, String( nodes.length ) );
		nodes.push( details( node ) );

	} );
	// The port's materials cannot carry a name from a file.
	scene.traverse( ( { material } ) => material && [ material ].flat().forEach( ( m ) => m.name !== '__DEFAULT' && ( m.name = '' ) ) );
	const out = {
		scene: object( scene ),
		nodes,
		animations: scene.animations.map( ( c ) => ( { name: c.name, duration: number( c.duration ), tracks: c.tracks.map( ( t ) => track( t, names ) ) } ) ),
	};
	if ( kinematics && kinematics.joints ) {

		out.joints = Object.entries( kinematics.joints ).map( ( [ index, j ] ) => ( {
			index, sid: j.sid, name: j.name, axis: numbers( j.axis ), limits: numbers( [ j.limits.min, j.limits.max ] ),
			type: j.type, static: j.static, middle: number( j.middlePosition ),
		} ) );
		out.poses = Object.entries( joints ).flatMap( ( [ index, values ] ) => values.map( ( value ) => {

			kinematics.setJointValue( index, value );
			const poses = [];
			scene.traverse( ( node ) => poses.push( numbers( node.matrix.elements ) ) );
			return { value: number( kinematics.getJointValue( index ) ), poses };

		} ) );

	}

	return out;

}

export const cases = async ( { addon, three } ) => {

	const { ColladaLoader } = await addon( 'loaders/ColladaLoader.js' );
	const { TGALoader } = await addon( 'loaders/TGALoader.js' );
	const parse = ( text, options = {} ) => describe( recordRequests( three, () => new ColladaLoader().parse( text, 'base/' ), TGALoader ), options.joints );
	const asset = ( name, options ) => ( { name, asset: `models/collada/${ name }.dae`, options, parse } );
	return [
		...[ 'Cobra_s350', 'skin_and_morph', 'elf/elf', 'pump/pump', 'stormtrooper/stormtrooper', 'test/polygons', 'test/polygons_concave' ].map( ( name ) => asset( name ) ),
		asset( 'abb_irb52_7_120', { joints: { joint_1: [ 40 ], joint_2: [ - 20 ] } } ),
		...Object.entries( FILES ).map( ( [ name, content ] ) => {

			const [ text, options ] = [ content ].flat();
			return { name, input: text, options, parse };

		} ),
	];

};
