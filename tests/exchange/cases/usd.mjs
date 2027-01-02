import { archiveTools } from '../run.mjs';
import { clip, number, numbers, object } from '../describe.mjs';
import { material, texture } from '../materials.mjs';
import { light, skin } from '../nodes.mjs';

export const browser = true;
export const binary = true;

const layer = ( content, header = '' ) => `#usda 1.0\n(\n${ header }\n)\n${ content }`;
const prim = ( type, name, content = '', metadata = '' ) => `def ${ type } "${ name }"${ metadata && ` (\n${ metadata }\n)` }\n{\n${ content }\n}\n`;
const order = ( ...ops ) => `uniform token[] xformOpOrder = [${ ops.map( ( op ) => `"${ op }"` ) }]`;
const samples = ( name, frames ) => `${ name }.timeSamples = {\n${ Object.entries( frames ).map( ( [ time, value ] ) => `${ time }: ${ value },` ).join( '\n' ) }\n}`;

const QUAD = `int[] faceVertexCounts = [4]
int[] faceVertexIndices = [0, 1, 2, 3]
point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0.5), (0, 1, 0)]`;
// Two quads that share an edge.
const STRIP = `int[] faceVertexCounts = [4, 4]
int[] faceVertexIndices = [0, 1, 2, 3, 1, 4, 5, 2]
point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (1, 0, 1), (1, 1, 1)]`;
const UVS = 'texCoord2f[] primvars:st = [(0,0), (1,0), (1,1), (0,1)]';
const mesh = ( name, content, points = QUAD ) => prim( 'Mesh', name, `${ points }\n${ content }` );
const subset = ( name, faces, content = '' ) => prim( 'GeomSubset', name, `int[] indices = [${ faces }]\n${ content }` );
const shader = ( name, id, content = '' ) => prim( 'Shader', name, `uniform token info:id = "${ id }"\n${ content }` );
const paint = ( name, content, ...nodes ) => prim( 'Material', name, shader( 'surface', 'UsdPreviewSurface', content ) + nodes.join( '' ) );
const bind = ( path ) => `rel material:binding = <${ path }>`;
const colored = ( name, color ) => paint( name, `color3f inputs:diffuseColor = (${ color })` );
const image = ( name, file, content = '' ) => shader( name, 'UsdUVTexture', `asset inputs:file = @${ file }@\n${ content }` );

const SCENE = layer( `def Xform "root"
{
    double3 xformOp:translate = (1, 2, 3)
    ${ order( 'xformOp:translate' ) }
    ${ mesh( 'quad', `${ UVS }\n${ bind( '/paint' ) }` ) }
}
${ colored( 'paint', '0.1, 0.4, 0.8' ) }`, 'upAxis = "Z"\nmetersPerUnit = 0.01' );

const MOTION = layer( prim( 'Xform', 'box', `${ samples( 'double3 xformOp:translate', { 0: '(1, 2, 3)', 24: '(4, 5, 6)' } ) }
${ order( 'xformOp:translate' ) }
${ prim( 'Cube', 'shape', 'double size = 3' ) }` ), 'timeCodesPerSecond = 24' );

const ROTATIONS = [ 'XYZ', 'XZY', 'YXZ', 'YZX', 'ZXY', 'ZYX' ];
const TRANSFORMS = layer( [
	...ROTATIONS.map( ( axes ) => prim( 'Xform', `rotate${ axes }`, `float3 xformOp:rotate${ axes } = (20, 30, 50)\n${ order( `xformOp:rotate${ axes }` ) }` ) ),
	prim( 'Xform', 'pivoted', `double3 xformOp:translate = (1, 2, 3)
double3 xformOp:translate:pivot = (0.5, 0, 0.25)
float3 xformOp:rotateZYX = (10, 20, 30)
${ order( 'xformOp:translate', 'xformOp:translate:pivot', 'xformOp:rotateZYX', '!invert!xformOp:translate:pivot' ) }` ),
	prim( 'Xform', 'axes', `float xformOp:rotateX = 10\nfloat xformOp:rotateY = 20\nfloat xformOp:rotateZ = 30
${ order( 'xformOp:rotateZ', '!invert!xformOp:rotateY', 'xformOp:rotateX', 'xformOp:unknown' ) }` ),
	prim( 'Xform', 'mirrored', `float3 xformOp:scale = (-1, -2, -3)\nquatf xformOp:orient = (0.5, 0.5, 0.5, 0.5)
${ order( 'xformOp:orient', 'xformOp:scale' ) }` ),
	prim( 'Xform', 'matrix', `matrix4d xformOp:transform = ((2, 0, 0, 0), (0, 0, 2, 0), (0, -2, 0, 0), (1, 2, 3, 1))\n${ order( 'xformOp:transform' ) }` ),
	prim( 'Xform', 'no_order', 'double3 xformOp:translate = (1, 2, 3)\nfloat3 xformOp:rotateXYZ = (10, 20, 30)\nfloat3 xformOp:scale = (1, 2, 3)' ),
	prim( 'Xform', 'no_order_pivot', 'double3 xformOp:translate:pivot = (1, 2, 3)\nquatf xformOp:orient = (0.5, 0.5, 0.5, 0.5)\nfloat xformOp:scale = 2' ),
].join( '' ) );

const COMMENTS = `#usda 1.0
/* def Cube "not" {} " */
def Xform "a" # of "this"
{
    string note = "a /* is no comment" # but this is
    double3 xformOp:translate = (1, /* two */ 2, 3)
    string other = 'nor "is" */ this \\' /*'
    string doc = """several /* lines
    with "quotes" */
"""
    string unclosed = "ends with the line /*
    ${ order( 'xformOp:translate' ) }
    /* over
    lines */
    def Cube "b"
    {
        double size = 1
    }
}
`;

const BLOCKED = layer( `${ prim( 'Cube', 'box', 'double size = None\ntoken axis = None' ) }
${ prim( 'Cube', 'group', 'double size = {\n}\nfloat inputs:x.connect = {\n}' ) }
${ mesh( 'quad', `normal3f[] normals = None\n${ UVS.replace( /=.*/, '= None' ) }\ncolor3f[] primvars:displayColor = None\n${ bind( '/m' ) }` ) }
${ prim( 'Xform', 'moved', `float3 xformOp:scale = None\n${ samples( 'double3 xformOp:other', { 0: 'None', 1: '(1, 1, 1)' } ) }\n${ order( 'xformOp:scale', 'xformOp:other' ) }` ) }
def Material "m"
{
    ${ shader( 'surface', 'UsdPreviewSurface', 'float inputs:roughness = None\nfloat inputs:metallic = 0.25' ) }
}` );

const NEGATIVE_TIMES = layer( prim( 'Xform', 'box', `${ samples( 'double3 xformOp:translate', { 10: '(3, 0, 0)', '-5': '(1, 0, 0)', '-0.5': '(2, 0, 0)' } ) }
${ samples( 'float3 xformOp:rotateXYZ', { '-5': '(0, 0, 0)', 10: '(10, 20, 30)' } ) }
${ samples( 'float3 xformOp:scale', { 0: '(1, 1, 1)', 10: '(1, 2, 3)' } ) }
${ order( 'xformOp:translate', 'xformOp:rotateXYZ', 'xformOp:scale' ) }` ), 'framesPerSecond = 10' );

const DISPLAY = 'color3f[] primvars:displayColor = [(0.2, 0.4, 0.6)]\nfloat[] primvars:displayOpacity = [0.5]';
const DISPLAYED = layer( [
	prim( 'Sphere', 'ball', DISPLAY ),
	mesh( 'quad', DISPLAY ),
	mesh( 'subsets', `${ DISPLAY }\n${ subset( 'a', [ 0 ] ) }${ subset( 'b', [ 1 ], bind( '/red' ) ) }`, STRIP ),
	prim( 'Cube', 'painted', `${ DISPLAY }\n${ bind( '/red' ) }` ),
	mesh( 'several', 'color3f[] primvars:displayColor = [(1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 1)]\nfloat[] primvars:displayOpacity = [0.5, 0.25, 1, 1]' ),
	colored( 'red', '1, 0, 0' ),
].join( '' ) );

const scheme = ( name ) => `uniform token subdivisionScheme = "${ name }"`;
const SUBSETS = subset( 'a', [ 1 ] ) + subset( 'b', [ 0 ] );
const NORMALS = layer( [
	...[ 'none', 'bilinear', 'catmullClark' ].flatMap( ( name ) => [
		mesh( name, scheme( name ), STRIP ),
		mesh( `${ name }_subsets`, `${ scheme( name ) }\n${ SUBSETS }`, STRIP ),
	] ),
	mesh( 'own', `${ scheme( 'none' ) }\nnormal3f[] normals = [(0, 0, 1), (0, 1, 0), (1, 0, 0), (0, 0, -1)]` ),
	mesh( 'indexed', `normal3f[] primvars:normals = [(0, 0, 1), (1, 0, 0)]\nint[] primvars:normals:indices = [0, 1, 1, 0, 0, 0, 1, 1]`, STRIP ),
	mesh( 'of_faces', `normal3f[] normals = [(0, 0, 1), (0, 0, 1), (0, 0, 1), (0, 0, 1), (1, 0, 0), (1, 0, 0), (1, 0, 0), (1, 0, 0)]\n${ SUBSETS }`, STRIP ),
	mesh( 'no_faces', scheme( 'none' ), 'point3f[] points = [(0, 0, 0), (1, 0, 0), (0, 1, 0)]' ),
	prim( 'Mesh', 'empty' ),
].join( '' ) );

const UV_SETS = layer( [
	mesh( 'indexed', 'texCoord2f[] primvars:st = [(0, 0), (1, 0.5)]\nint[] primvars:st:indices = [0, 1, 1, 0, 0, 0, 1, 1]\ntexCoord2f[] primvars:st1 = [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0)]', STRIP ),
	mesh( 'indexed_subsets', `texCoord2f[] primvars:map1 = [(0, 0), (1, 0.5)]\nint[] primvars:map1:indices = [0, 1, 1, 0, 0, 0, 1, 1]\nfloat2[] primvars:st1 = [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0), (7, 0)]\n${ SUBSETS }`, STRIP ),
	mesh( 'by_face', 'float2[] primvars:UVMap = [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0), (7, 0)]', STRIP ),
	mesh( 'hole', 'int[] primvars:arnold:polygon_holes = [1, 0]', `int[] faceVertexCounts = [4, 4]
int[] faceVertexIndices = [0, 1, 2, 3, 4, 5, 6, 7]
point3f[] points = [(0, 0, 0), (4, 0, 0), (4, 4, 0), (0, 4, 0), (1, 1, 0), (1, 2, 0), (2, 2, 0), (2, 1, 0)]` ),
	mesh( 'concave', '', `int[] faceVertexCounts = [5, 3]
int[] faceVertexIndices = [0, 1, 2, 3, 4, 0, 1, 2]
point3f[] points = [(0, 0, 0), (4, 0, 0), (1, 1, 0), (4, 4, 0), (0, 4, 0)]` ),
].join( '' ) );

const SHAPES = layer( [ 'Cube', 'Sphere', 'Cylinder', 'Cone', 'Capsule' ].flatMap( ( type ) => [
	prim( type, type ),
	prim( type, `${ type }_x`, 'double size = 1.5\ndouble radius = 0.75\ndouble height = 3\nuniform token axis = "X"' ),
] ).join( '' ) + prim( 'Cylinder', 'upright', `uniform token axis = "Y"\ndouble3 xformOp:translate = (1, 2, 3)\n${ order( 'xformOp:translate' ) }` ) );

const CAMERAS = layer( [
	prim( 'Camera', 'wide', 'float focalLength = 15\nfloat horizontalAperture = 32\nfloat verticalAperture = 18\nfloat2 clippingRange = (0.5, 300)' ),
	prim( 'Camera', 'flat', 'token projection = "orthographic"\nfloat horizontalAperture = 30\nfloat verticalAperture = 20\nfloat horizontalApertureOffset = 2\nfloat fStop = 4' ),
	prim( 'Camera', 'standard' ),
	prim( 'Camera', 'shifted', `float horizontalApertureOffset = 1\nfloat verticalApertureOffset = 2\nfloat focusDistance = 7\nfloat fStop = 2.8
float2 clippingRange = (0, 0)\ndouble3 xformOp:translate = (1, 2, 3)\n${ order( 'xformOp:translate' ) }` ),
].join( '' ) );

const LIGHTS = layer( [
	prim( 'DistantLight', 'sun', 'float inputs:intensity = 3\ncolor3f inputs:color = (1, 0.5, 0.25)' ),
	prim( 'DistantLight', 'turned', `float3 xformOp:rotateXYZ = (-45, 30, 0)\ndouble3 xformOp:translate = (1, 2, 3)\n${ order( 'xformOp:translate', 'xformOp:rotateXYZ' ) }` ),
	prim( 'SphereLight', 'bulb', 'float inputs:intensity = 2' ),
	prim( 'SphereLight', 'spot', 'float inputs:shaping:cone:angle = 30\nfloat inputs:shaping:cone:softness = 0.5' ),
	prim( 'SphereLight', 'old_names', 'float shaping:cone:angle = 30' ),
	prim( 'RectLight', 'panel', 'float inputs:width = 2\nfloat inputs:height = 3' ),
	prim( 'DiskLight', 'disk', 'float inputs:radius = 2' ),
	...[ 1500, 3000, 6600, 9000 ].map( ( kelvin ) => prim( 'RectLight', `k${ kelvin }`, `bool inputs:enableColorTemperature = true\nfloat inputs:colorTemperature = ${ kelvin }` ) ),
].join( '' ) );

const connect = ( type, input, path ) => `${ type } inputs:${ input }.connect = <${ path }>`;
const surfaces = ( materials ) => layer( Object.entries( materials ).map( ( [ name, content ] ) => prim( 'Cube', `${ name }_box`, bind( `/${ name }` ) ) + content( name ) ).join( '' ) );
const textured = ( content, ...nodes ) => ( name ) => paint( name, content.replaceAll( '$', `/${ name }` ), ...nodes.map( ( node ) => node.replaceAll( '$', `/${ name }` ) ) );
const PREVIEW = surfaces( {
	defaults: textured( '' ),
	values: textured( `color3f inputs:diffuseColor = (0.1, 0.2, 0.3)\ncolor3f inputs:emissiveColor = (0.4, 0.5, 0.6)\nfloat inputs:roughness = 0.3\nfloat inputs:metallic = 0.7
float inputs:ior = 1.3\ncolor3f inputs:specularColor = (0.9, 0.8, 0.7)\nfloat inputs:clearcoat = 0.4\nfloat inputs:clearcoatRoughness = 0.2\nfloat inputs:opacity = 0.5` ),
	maps: textured( [
		connect( 'color3f', 'diffuseColor', '$/color.outputs:rgb' ), connect( 'color3f', 'emissiveColor', '$/glow.outputs:rgb' ),
		connect( 'normal3f', 'normal', '$/bumps.outputs:rgb' ), connect( 'float', 'roughness', '$/orm.outputs:g' ),
		connect( 'float', 'metallic', '$/orm.outputs:b' ), connect( 'float', 'occlusion', '$/orm.outputs:r' ), connect( 'color3f', 'specularColor', '$/color.outputs:rgb' ),
		connect( 'float', 'opacity', '$/color.outputs:a' ),
	].join( '\n' ),
	image( 'color', './maps/color.png', 'token inputs:wrapS = "mirror"\ntoken inputs:wrapT = "clamp"\nfloat4 inputs:scale = (0.5, 0.25, 0.75, 1)' ),
	image( 'glow', 'maps/glow.png', `float4 inputs:bias = (0.5, 0.25, 0.75, 1)\n${ connect( 'float2', 'st', '$/second.outputs:result' ) }` ),
	shader( 'second', 'UsdPrimvarReader_float2', 'string inputs:varname = "st1"' ),
	image( 'bumps', 'maps/bumps.png', `float4 inputs:scale = (2, 3, 2, 1)\nfloat4 inputs:bias = (-1, -1, -1, 0)\n${ connect( 'float2', 'st', '$/transform.outputs:result' ) }` ),
	shader( 'transform', 'UsdTransform2d', `float2 inputs:scale = (2, 3)\nfloat2 inputs:translation = (0.25, 0.5)\nfloat inputs:rotation = 90\n${ connect( 'float2', 'in', '$/third.outputs:result' ) }` ),
	shader( 'third', 'UsdPrimvarReader_float2', 'token inputs:varname = "st1"' ),
	image( 'orm', 'maps/orm.png' ) ),
	scaled_glow: textured( connect( 'color3f', 'emissiveColor', '$/glow.outputs:rgb' ), image( 'glow', 'glow.png', 'float4 inputs:scale = (0.5, 0.25, 0.75, 1)' ) ),
	cut_out: textured( `float inputs:opacityThreshold = 0.5\n${ connect( 'float', 'opacity', '$/color.outputs:a' ) }`, image( 'color', 'color.png' ) ),
	unconnected: textured( `${ connect( 'color3f', 'diffuseColor', '/none.outputs:rgb' ) }\ncolor3f inputs:diffuseColor = (0.1, 0.2, 0.3)` ),
} );

const arnold = ( content, ...nodes ) => ( name ) => prim( 'Material', name, [ shader( 'surface', 'arnold:openpbr_surface', content ), ...nodes ].join( '' ).replaceAll( '$', `/${ name }` ) );
const OPEN_PBR = surfaces( {
	plain: arnold( '' ),
	values: arnold( `color3f inputs:base_color = (0.1, 0.2, 0.3)\nfloat inputs:base_metalness = 0.6\nfloat inputs:specular_roughness = 0.35
color3f inputs:emission_color = (0.5, 0.25, 1)\nfloat inputs:emission_luminance = 2\nfloat inputs:transmission_weight = 0.8\nfloat inputs:transmission_depth = 3
color3f inputs:transmission_color = (0.2, 0.9, 0.4)\nfloat inputs:geometry_opacity = 0.9\nfloat inputs:specular_ior = 1.4\nfloat inputs:coat_weight = 0.3\nfloat inputs:coat_roughness = 0.1
float inputs:thin_film_weight = 0.5\nfloat inputs:thin_film_ior = 1.6\nfloat inputs:thin_film_thickness = 0.45\nfloat inputs:specular_weight = 0.7
color3f inputs:specular_color = (0.9, 0.8, 0.7)\nfloat inputs:specular_roughness_anisotropy = 0.25` ),
	maps: arnold( [
		connect( 'color3f', 'base_color', '$/correct.outputs:out' ), connect( 'float', 'base_metalness', '$/graph.outputs:metal' ), connect( 'float', 'specular_roughness', '$/convert.outputs:out' ),
		connect( 'color3f', 'emission_color', '$/glow.outputs:out' ), connect( 'normal3f', 'geometry_normal', '$/bump.outputs:out' ), 'float inputs:emission_luminance = 4',
	].join( '\n' ),
	shader( 'correct', 'arnold:color_correct', connect( 'color4f', 'input', '$/color.outputs:out' ) ),
	shader( 'color', 'arnold:image', 'string inputs:filename = "maps/color.png"' ),
	shader( 'convert', 'ND_convert_color3_float', connect( 'color3f', 'in', '$/rough.outputs:out' ) ),
	shader( 'rough', 'ND_image_color3', 'asset inputs:file = @maps/rough.png@' ),
	prim( 'NodeGraph', 'graph', 'float outputs:metal.connect = <$/metal.outputs:out>' ),
	shader( 'metal', 'MayaND_fileTexture_color4', connect( 'color4f', 'inColor', '$/color.outputs:out' ) ),
	shader( 'glow', 'arnold:image', 'string inputs:filename = "maps/glow.png"' ),
	shader( 'bump', 'arnold:bump2d', connect( 'float', 'bump_map', '$/normal.outputs:out' ) ),
	shader( 'normal', 'arnold:image', 'string inputs:filename = "maps/normal.png"' ) ),
} );

const MATRIX = '((1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 1, 0), (0, $, 0, 1))';
const matrices = ( ...heights ) => heights.map( ( y ) => MATRIX.replace( '$', y ) );
const SKINNED = ( joints, extra = '' ) => layer( prim( 'SkelRoot', 'figure', `${ mesh( 'body', `int[] primvars:skel:jointIndices = [${ joints.flatMap( ( v ) => v[ 0 ] ) }]
float[] primvars:skel:jointWeights = [${ joints.flatMap( ( v ) => v[ 1 ] ) }]
matrix4d primvars:skel:geomBindTransform = ${ matrices( 0.5 ) }\nrel skel:skeleton = </figure/rig>\n${ extra }` ) }
${ prim( 'Skeleton', 'rig', `uniform token[] joints = ["hip", "hip/knee", "hip/knee/foot", "tail", "hip/arm"]
uniform matrix4d[] bindTransforms = [${ matrices( 0, 1, 2, 3, 4 ) }]
uniform matrix4d[] restTransforms = [${ matrices( 0, 1, 1, 3, 4 ) }]` ) }
${ prim( 'SkelAnimation', 'walk', `uniform token[] joints = ["hip", "hip/knee"]
${ samples( 'quatf[] rotations', { 0: '[(1, 0, 0, 0), (1, 0, 0, 0)]', 12: '[(0.5, 0.5, 0.5, 0.5), (0, 1, 0, 0)]' } ) }
${ samples( 'float3[] translations', { 0: '[(0, 0, 0), (0, 1, 0)]', 12: '[(0, 0.5, 0), (0, 2, 0)]' } ) }
${ samples( 'half3[] scales', { 0: '[(1, 1, 1), (1, 1, 1)]', 6: '[(1, 1, 1)]' } ) }` ) }` ), 'timeCodesPerSecond = 12' );
const TWO_JOINTS = [ [ [ 0, 1 ], [ 1, 0 ] ], [ [ 0, 1 ], [ 0.5, 0.5 ] ], [ [ 1, 0 ], [ 0.75, 0.25 ] ], [ [ 2, 3 ], [ 0, 1 ] ] ];
const FIVE_JOINTS = [ [ [ 0, 1, 2, 3, 4 ], [ 0.1, 0.2, 0.3, 0.25, 0.15 ] ], [ [ 4, 3, 2, 1, 0 ], [ 0, 0, 0, 0, 1 ] ], [ [ 0, 1, 2, 3, 4 ], [ 0, 0, 0, 0, 0 ] ], [ [ 0, 1, 2, 3, 4 ], [ 0.2, 0.2, 0.2, 0.2, 0.2 ] ] ];

const VARIANTS = layer( prim( 'Xform', 'car', `variantSet "paint" = {
"blue" {
    ${ prim( 'Cube', 'blue_part' ) }
}
"red" {
    ${ prim( 'Cube', 'red_part' ) }
}
}`, 'variants = {\nstring paint = "red"\n}\nprepend variantSets = "paint"' ) );

const BINDINGS = layer( `${ prim( 'Xform', 'strong', `rel material:binding = </red> (
bindMaterialAs = "strongerThanDescendants"
)
${ prim( 'Cube', 'child', bind( '/blue' ) ) }` ) }
${ prim( 'Xform', 'weak', `${ bind( '/red' ) }\n${ prim( 'Cube', 'child', bind( '/blue' ) ) }${ prim( 'Cube', 'inherits' ) }` ) }
${ prim( 'Xform', 'block', `rel material:binding = </red> (
bindMaterialAs = {
}
)
${ prim( 'Cube', 'child', bind( '/blue' ) ) }` ) }
${ prim( 'Xform', 'scoped', `${ prim( 'Cube', 'unbound' ) }${ prim( 'Scope', 'Looks', colored( 'own', '0, 1, 0' ) ) }` ) }
${ colored( 'red', '1, 0, 0' ) }${ colored( 'blue', '0, 0, 1' ) }` );

const PNG = Uint8Array.from( atob( 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP438AAAAQBAYDFKhhdAAAAAElFTkSuQmCC' ), ( c ) => c.charCodeAt( 0 ) );
const refer = ( name, file, content = '' ) => prim( 'Xform', name, content, `prepend references = @${ file }@` );
const PACKAGES = {
	reference: { 'root.usda': refer( 'instance', './child.usda' ).replace( 'usda@', 'usda@</box>' ), 'child.usda': MOTION },
	images: { 'root.usda': PREVIEW, 'maps/color.png': PNG, 'maps/glow.png': PNG, 'deep/maps/bumps.png': PNG, 'orm.png': PNG },
	single_mesh: {
		'root.usda': layer( refer( 'smooth', 'smooth.usda', bind( '/red' ) ) + refer( 'faceted', 'faceted.usda', bind( '/red' ) ) + refer( 'own', 'faceted.usda' ) + refer( 'none', 'missing.usda' ) + colored( 'red', '1, 0, 0' ) ),
		'smooth.usda': layer( mesh( 'quad', '' ) ), 'faceted.usda': layer( mesh( 'quad', scheme( 'none' ) ) ),
	},
	folders: { 'scene/root.usda': refer( 'a', '../scene/parts/part.usda' ) + refer( 'b', './parts/part.usda' ), 'scene/parts/part.usda': CAMERAS },
	missing_layer: { 'image.png': new Uint8Array() },
};

// `TypeEnum`.
const T = { Bool: 1, Int: 3, Float: 8, Token: 11, Vec2d: 19, Vec2f: 20, Vec2h: 21, Vec3d: 23, Vec3f: 24, Vec3h: 25, Vec4d: 27, Vec4f: 28, Vec4h: 29, Matrix4d: 15, PathListOp: 34, TokenVector: 41, TimeSamples: 46, DoubleVector: 48 };
const ATTRIBUTE = 1, PRIM = 6, RELATIONSHIP = 8;

// A binary layer of the first versions, whose sections are not compressed.
function crate( specs ) {

	const HEADER = 88, INLINED = 1n << 62n, ARRAY = 1n << 63n;
	const bytes = new Array( HEADER ).fill( 0 );
	const tokens = [], paths = new Map(), fields = [], fieldSets = [], table = [];
	const append = ( size, set, ...values ) => {

		const view = new DataView( new ArrayBuffer( size * values.length ) );
		values.forEach( ( value, i ) => view[ set ]( i * size, value, true ) );
		bytes.push( ...new Uint8Array( view.buffer ) );

	};

	const u32 = ( ...values ) => append( 4, 'setUint32', ...values ), i32 = ( ...values ) => append( 4, 'setInt32', ...values );
	const u64 = ( ...values ) => append( 8, 'setBigUint64', ...values.map( BigInt ) );
	const f32 = ( ...values ) => append( 4, 'setFloat32', ...values ), f64 = ( ...values ) => append( 8, 'setFloat64', ...values );
	const token = ( text ) => tokens.includes( text ) ? tokens.indexOf( text ) : tokens.push( text ) - 1;
	const path = ( text ) => paths.has( text ) ? paths.get( text ) : ( paths.set( text, paths.size ), paths.size - 1 );
	const rep = ( type, payload, flags = 0n ) => BigInt( T[ type ] ) << 48n | BigInt( payload ) | flags;
	const stored = ( type, write, flags ) => {

		const at = bytes.length;
		write();
		return rep( type, at, flags );

	};

	// A field's value is [ type, … ], its numbers as they are written.
	const value = ( [ type, ...values ] ) => {

		if ( type === 'Token' ) return rep( type, token( values[ 0 ] ), INLINED );
		if ( type === 'small' ) return rep( values[ 0 ], values[ 1 ].reduce( ( sum, v, i ) => sum + ( ( v & 255 ) * 2 ** ( 8 * i ) ), 0 ), INLINED );
		if ( type === 'Float' ) return rep( type, new Uint32Array( Float32Array.of( values[ 0 ] ).buffer )[ 0 ], INLINED );
		if ( type === 'tokens' ) return stored( 'Token', () => u32( values.length, ...values.map( token ) ), ARRAY );
		if ( type === 'TokenVector' ) return stored( type, () => ( u64( values.length ), u32( ...values.map( token ) ) ) );
		if ( type === 'PathListOp' ) return stored( type, () => ( bytes.push( 1 << 1 ), u64( values.length ), u32( ...values.map( path ) ) ) );
		if ( type === 'Matrix4d' ) return stored( type, () => f64( ...values ) );
		if ( type === 'TimeSamples' ) {

			const times = stored( 'DoubleVector', () => ( u64( values[ 0 ].length ), f64( ...values[ 0 ] ) ) );
			const frames = values[ 1 ].map( value );
			return stored( type, () => u64( 8, times, 8, frames.length, ...frames ) );

		}

		const [ name, size, list ] = values;
		return stored( name, () => ( u32( list.length / size ), ( type === 'ints' ? i32 : f32 )( ...list ) ), ARRAY );

	};

	const section = ( name, write ) => {

		const at = bytes.length;
		write();
		table.push( [ name, at, bytes.length - at ] );

	};

	path( '/' );
	const records = specs.map( ( [ name, type, entries ] ) => {

		const record = [ path( name ), fieldSets.length, type ];
		for ( const [ field, content ] of Object.entries( entries ) ) fieldSets.push( fields.push( [ token( field ), value( content ) ] ) - 1 );
		fieldSets.push( - 1 );
		return record;

	} );
	const names = [ ...paths.keys() ];
	// What is above a path, and its own name.
	const split = ( name ) => name === '/' ? [ null, '' ] : name.match( /^(.*?)[/.]([^/.]*)$/ ).slice( 1 );
	const parent = ( name ) => split( name )[ 0 ] || ( name === '/' ? null : '/' );
	const write = ( [ name, ...siblings ] ) => {

		const children = names.filter( ( other ) => parent( other ) === name );
		u32( path( name ), token( split( name )[ 1 ] ) );
		bytes.push( ( children.length > 0 ? 1 : 0 ) | ( siblings.length > 0 ? 2 : 0 ) | ( name.includes( '.' ) ? 4 : 0 ) );
		const link = bytes.length;
		if ( children.length > 0 && siblings.length > 0 ) u64( 0 );
		if ( children.length > 0 ) write( children );
		if ( children.length > 0 && siblings.length > 0 ) new Uint8Array( new BigUint64Array( [ BigInt( bytes.length ) ] ).buffer ).forEach( ( byte, i ) => bytes[ link + i ] = byte );
		if ( siblings.length > 0 ) write( siblings );

	};

	section( 'PATHS', () => ( u64( names.length ), write( [ '/' ] ) ) );
	section( 'TOKENS', () => {

		const text = new TextEncoder().encode( tokens.map( ( t ) => t + '\0' ).join( '' ) );
		u64( tokens.length, text.length );
		bytes.push( ...text );

	} );
	section( 'FIELDS', () => fields.forEach( ( [ name, content ] ) => ( u32( name ), u64( content ) ) ) );
	section( 'FIELDSETS', () => i32( ...fieldSets ) );
	section( 'SPECS', () => records.forEach( ( record ) => i32( ...record ) ) );
	const start = bytes.length;
	u64( table.length );
	for ( const [ name, at, size ] of table ) {

		bytes.push( ...new TextEncoder().encode( name.padEnd( 16, '\0' ) ) );
		u64( at, size );

	}

	new TextEncoder().encode( 'PXR-USDC' ).forEach( ( byte, i ) => bytes[ i ] = byte );
	bytes[ 9 ] = 3;
	new Uint8Array( new BigUint64Array( [ BigInt( start ) ] ).buffer ).forEach( ( byte, i ) => bytes[ 16 + i ] = byte );
	return new Uint8Array( bytes );

}

const small = ( type, ...values ) => [ 'small', type, values ];
const attribute = ( type, value ) => ( { typeName: [ 'Token', type ], default: value } );
const BINARY = [
	[ '/', PRIM, { upAxis: [ 'Token', 'Y' ], metersPerUnit: [ 'Float', 0.5 ] } ],
	...[ [ 'vec3d', 'Vec3d' ], [ 'vec3h', 'Vec3h' ], [ 'vec3f', 'Vec3f' ] ].flatMap( ( [ name, type ] ) => [
		[ `/${ name }`, PRIM, { typeName: [ 'Token', 'Xform' ] } ],
		[ `/${ name }.xformOp:translate`, ATTRIBUTE, attribute( 'double3', small( type, 1, - 2, 3 ) ) ],
		[ `/${ name }.xformOpOrder`, ATTRIBUTE, attribute( 'token[]', [ 'tokens', 'xformOp:translate' ] ) ],
	] ),
	[ '/vec3d/quad', PRIM, { typeName: [ 'Token', 'Mesh' ] } ],
	[ '/vec3d/quad.faceVertexCounts', ATTRIBUTE, attribute( 'int[]', [ 'ints', 'Int', 1, [ 4 ] ] ) ],
	[ '/vec3d/quad.faceVertexIndices', ATTRIBUTE, attribute( 'int[]', [ 'ints', 'Int', 1, [ 0, 1, 2, 3 ] ] ) ],
	[ '/vec3d/quad.points', ATTRIBUTE, attribute( 'point3f[]', [ 'floats', 'Vec3f', 3, [ 0, 0, 0, 1, 0, 0, 1, 1, 0.5, 0, 1, 0 ] ] ) ],
	[ '/vec3d/quad.primvars:st', ATTRIBUTE, attribute( 'texCoord2f[]', [ 'floats', 'Vec2f', 2, [ 0, 0, 1, 0, 1, 1, 0, 1 ] ] ) ],
	[ '/vec3d/quad.subdivisionScheme', ATTRIBUTE, attribute( 'token', [ 'Token', 'none' ] ) ],
	[ '/vec3d/quad.material:binding', RELATIONSHIP, { targetPaths: [ 'PathListOp', '/m' ] } ],
	[ '/m', PRIM, { typeName: [ 'Token', 'Material' ] } ],
	[ '/m/surface', PRIM, { typeName: [ 'Token', 'Shader' ] } ],
	[ '/m/surface.info:id', ATTRIBUTE, attribute( 'token', [ 'Token', 'UsdPreviewSurface' ] ) ],
	[ '/m/surface.inputs:metallic', ATTRIBUTE, attribute( 'float', [ 'Float', 0.25 ] ) ],
	[ '/m/surface.inputs:diffuseColor', ATTRIBUTE, { typeName: [ 'Token', 'color3f' ], connectionPaths: [ 'PathListOp', '/m/image.outputs:rgb' ] } ],
	[ '/m/surface.inputs:normal', ATTRIBUTE, { typeName: [ 'Token', 'normal3f' ], connectionPaths: [ 'PathListOp', '/m/bumps.outputs:rgb' ] } ],
	...[ [ 'image', 'Vec4d', 'Vec2d' ], [ 'bumps', 'Vec4h', 'Vec2f' ] ].flatMap( ( [ name, vec4, vec2 ] ) => [
		[ `/m/${ name }`, PRIM, { typeName: [ 'Token', 'Shader' ] } ],
		[ `/m/${ name }.info:id`, ATTRIBUTE, attribute( 'token', [ 'Token', 'UsdUVTexture' ] ) ],
		[ `/m/${ name }.inputs:file`, ATTRIBUTE, attribute( 'asset', [ 'Token', `${ name }.png` ] ) ],
		[ `/m/${ name }.inputs:scale`, ATTRIBUTE, attribute( 'float4', small( vec4, 2, 3, - 1, 1 ) ) ],
		[ `/m/${ name }.inputs:st`, ATTRIBUTE, { typeName: [ 'Token', 'float2' ], connectionPaths: [ 'PathListOp', `/m/${ name }_at.outputs:result` ] } ],
		[ `/m/${ name }_at`, PRIM, { typeName: [ 'Token', 'Shader' ] } ],
		[ `/m/${ name }_at.info:id`, ATTRIBUTE, attribute( 'token', [ 'Token', 'UsdTransform2d' ] ) ],
		[ `/m/${ name }_at.inputs:scale`, ATTRIBUTE, attribute( 'float2', small( vec2, 2, - 3 ) ) ],
	] ),
	[ '/moving', PRIM, { typeName: [ 'Token', 'Xform' ], properties: [ 'TokenVector', 'xformOp:transform' ] } ],
	[ '/moving.xformOpOrder', ATTRIBUTE, attribute( 'token[]', [ 'tokens', 'xformOp:transform' ] ) ],
	[ '/moving.xformOp:transform', ATTRIBUTE, { typeName: [ 'Token', 'matrix4d' ], timeSamples: [ 'TimeSamples', [ 0, 12 ], [
		[ 'Matrix4d', 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 2, 3, 1 ], [ 'Matrix4d', 0, 2, 0, 0, - 2, 0, 0, 0, 0, 0, 2, 0, 4, 5, 6, 1 ],
	] ] } ],
];

function surface( m ) {

	const out = material( m );
	// three works it out of the index of refraction.
	out.reflectivity = null;
	const maps = [ m.map, m.aoMap, m.normalMap, m.emissiveMap, m.roughnessMap, m.metalnessMap, m.specularColorMap ];
	return Object.assign( out, {
		physical: numbers( [
			m.ior, m.specularIntensity, m.clearcoat, m.clearcoatRoughness, m.transmission, m.thickness, m.attenuationDistance,
			m.iridescence, m.iridescenceIOR, m.iridescenceThicknessMinimum, m.iridescenceThicknessMaximum, m.anisotropy, m.alphaTest,
		] ),
		colors: [ m.specularColor, m.attenuationColor ].map( ( c ) => numbers( [ c.r, c.g, c.b ] ) ),
		normalScale: numbers( m.normalScale ),
		more_maps: maps.slice( 4 ).map( texture ),
		coordinates: maps.map( ( map ) => map && [ map.channel, number( map.rotation ) ] ),
	} );

}

function details( o ) {

	const out = {};
	if ( o.isPerspectiveCamera ) out.camera = numbers( [ o.fov, o.aspect, o.near, o.far, o.filmGauge, o.filmOffset, o.focus, o.userData.verticalApertureOffset ?? 0 ] );
	if ( o.isOrthographicCamera ) out.camera = numbers( [ o.left, o.right, o.top, o.bottom, o.near, o.far ] );
	if ( o.isCamera ) out.aperture = [ number( o.userData.fStop ), o.userData.usdProjection ];
	if ( o.isLight ) out.light = light( o );
	if ( o.isRectAreaLight ) out.size = numbers( [ o.width, o.height ] );
	if ( o.material ) out.materials = [ o.material ].flat().map( surface );
	if ( o.skeleton && o.isSkinnedMesh ) out.skin = skin( o );
	return out;

}

// Runs `parse` with images that are there at once. Of one that is not in the
// package, its URL is recorded.
function withImages( { ImageLoader }, parse ) {

	const { load } = ImageLoader.prototype;
	ImageLoader.prototype.load = ( url, onLoad ) => onLoad( { url } );
	try {

		return parse();

	} finally {

		ImageLoader.prototype.load = load;

	}

}

export const cases = async ( { addon, three } ) => {

	const { USDLoader } = await addon( 'loaders/USDLoader.js' );
	const { strToU8, zipSync } = await archiveTools( addon );
	const parse = ( data, { path } ) => {

		const scene = withImages( three, () => new USDLoader().parse( data, path ) );
		const nodes = [];
		scene.traverse( ( o ) => {

			for ( const m of [ o.material ?? [] ].flat() ) for ( const map of Object.values( m ) ) {

				if ( map?.isTexture && ! map.image.url.startsWith( 'blob:' ) ) map.requested = map.image.url;

			}

			// The port has no pivots, and moves the object instead.
			if ( o.pivot ) {

				o.updateMatrix();
				o.position.setFromMatrixPosition( o.matrix );

			}

			nodes.push( o );

		} );
		return { scene: object( scene ), nodes: nodes.map( details ), animations: scene.animations.map( clip ), skeleton: scene.skeleton !== undefined };

	};

	const zip = ( files ) => zipSync( Object.fromEntries( Object.entries( files ).map( ( [ name, data ] ) => [ name, typeof data === 'string' ? strToU8( data ) : data ] ) ) );
	const layers = {
		mesh: SCENE, motion: MOTION, transforms: TRANSFORMS, comments: COMMENTS, blocked: BLOCKED, negative_times: NEGATIVE_TIMES,
		display: DISPLAYED, normals: NORMALS, uvs: UV_SETS, shapes: SHAPES, cameras: CAMERAS, lights: LIGHTS,
		preview_surface: PREVIEW, open_pbr: OPEN_PBR, variants: VARIANTS, bindings: BINDINGS,
		skin: SKINNED( TWO_JOINTS ), skin_five_joints: SKINNED( FIVE_JOINTS ),
		skin_own_joints: SKINNED( TWO_JOINTS, 'uniform token[] skel:joints = ["tail", "hip", "hip/arm", "hip/knee"]' ),
		skin_subsets: SKINNED( TWO_JOINTS, subset( 'a', [ 0 ] ) ),
		no_faces: layer( mesh( 'points', '', 'point3f[] points = [(0, 0, 0)]' ) ),
		empty: '', no_prims: '#usda 1.0\n',
	};
	const at = ( name, input, path = '' ) => ( { name, input, options: { path }, parse } );
	return [
		...Object.entries( layers ).map( ( [ name, text ] ) => at( name, strToU8( text ) ) ),
		at( 'with_path', strToU8( PREVIEW ), 'base' ),
		at( 'with_slash', strToU8( PREVIEW ), 'base/' ),
		...Object.entries( PACKAGES ).map( ( [ name, files ] ) => at( name, zip( files ) ) ),
		at( 'binary', crate( BINARY ) ),
		{ name: 'saeukkang', asset: 'models/usdz/saeukkang.usdz', options: { path: '' }, parse },
	];

};
