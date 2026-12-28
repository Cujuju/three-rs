import { archiveTools } from '../run.mjs';
import { clip, object } from '../describe.mjs';

export const browser = true;
export const binary = true;

const mesh = `#usda 1.0
(
    upAxis = "Z"
    metersPerUnit = 0.01
)
def Xform "root"
{
    double3 xformOp:translate = (1, 2, 3)
    uniform token[] xformOpOrder = ["xformOp:translate"]
    def Mesh "quad"
    {
        int[] faceVertexCounts = [4]
        int[] faceVertexIndices = [0, 1, 2, 3]
        point3f[] points = [(0,0,0), (1,0,0), (1,1,0), (0,1,0)]
        texCoord2f[] primvars:st = [(0,0), (1,0), (1,1), (0,1)]
        rel material:binding = </paint>
    }
}
def Material "paint"
{
    token outputs:surface.connect = </paint/surface.outputs:surface>
    def Shader "surface"
    {
        uniform token info:id = "UsdPreviewSurface"
        color3f inputs:diffuseColor = (0.1, 0.4, 0.8)
    }
}
`;
const motion = `#usda 1.0
(
    timeCodesPerSecond = 24
)
def Xform "box"
{
    double3 xformOp:translate.timeSamples = {
        0: (1, 2, 3),
        24: (4, 5, 6),
    }
    uniform token[] xformOpOrder = ["xformOp:translate"]
    def Cube "shape"
    {
        double size = 3
    }
}
`;

const cameras = `#usda 1.0
def Camera "wide"
{
    float focalLength = 15
    float horizontalAperture = 32
    float verticalAperture = 18
    float2 clippingRange = (0.5, 300)
}
def Camera "flat"
{
    token projection = "orthographic"
    float horizontalAperture = 30
    float verticalAperture = 20
}
`;

export const cases = async ( { addon } ) => {

	const { USDLoader } = await addon( 'loaders/USDLoader.js' );
	const { strToU8, zipSync } = await archiveTools( addon );
	const parse = ( data ) => {

		const scene = new USDLoader().parse( data, '' );
		const perspective = [], orthographic = [];
		scene.traverse( ( c ) => {

			if ( c.isPerspectiveCamera ) perspective.push( [ c.fov, c.aspect, c.near, c.far ] );
			if ( c.isOrthographicCamera ) orthographic.push( [ c.left, c.right, c.top, c.bottom, c.near, c.far ] );

		} );
		return { scene: object( scene ), animations: scene.animations.map( clip ), perspective, orthographic };

	};
	const reference = `#usda 1.0
def Xform "instance" (
    prepend references = @./child.usda@</box>
)
{
}
`;
	return [
		{ name: 'mesh', input: mesh, parse },
		{ name: 'cameras', input: cameras, parse },
		{ name: 'motion', input: motion, parse },
		{ name: 'reference', input: zipSync( { 'root.usda': strToU8( reference ), 'child.usda': strToU8( motion ) } ), parse },
		{ name: 'crate', asset: 'models/usdz/saeukkang.usdz', parse },
		{ name: 'missing_layer', input: zipSync( { 'image.png': new Uint8Array() } ), parse },
	];

};
