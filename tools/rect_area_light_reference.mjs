// What `tests/rect_area_light.rs` compares the port with, as JSON on stdout:
// the LTC tables of `RectAreaLightTexturesLib`, and the pose and colours of a
// `RectAreaLightHelper`, both run from the pinned checkout.
//
//     node tools/rect_area_light_reference.mjs <three.js checkout>
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { register } from 'node:module';

const url = ( file ) => pathToFileURL( path.join( process.argv[ 2 ], file ) ).href;

// The addons import the bare specifier 'three'.
const three = url( 'build/three.module.js' );
register( 'data:text/javascript,' + encodeURIComponent( `
export function resolve( specifier, context, next ) {
	return specifier === 'three' ? { url: ${ JSON.stringify( three ) }, shortCircuit: true } : next( specifier, context );
}` ) );

const THREE = await import( three );
const { RectAreaLightTexturesLib } = await import( url( 'examples/jsm/lights/RectAreaLightTexturesLib.js' ) );
const { RectAreaLightHelper } = await import( url( 'examples/jsm/helpers/RectAreaLightHelper.js' ) );

RectAreaLightTexturesLib.init();
const tables = {};
for ( const name of [ 'LTC_HALF_1', 'LTC_HALF_2', 'LTC_FLOAT_1', 'LTC_FLOAT_2' ] ) {

	const { image, minFilter, magFilter } = RectAreaLightTexturesLib[ name ];
	const { data, width, height } = image;
	tables[ name ] = {
		width, height,
		minNearest: minFilter === THREE.NearestFilter,
		magLinear: magFilter === THREE.LinearFilter,
		bytes: Buffer.from( data.buffer, data.byteOffset, data.byteLength ).toString( 'hex' )
	};

}

// Scenarios: a parent that scales and turns the light, `setLTC` aside; then
// the helper's own colour; then a light dimmer than 1.
function helper( intensity, color ) {

	const parent = new THREE.Group();
	parent.position.set( 1, 2, 3 );
	parent.rotation.set( 0.3, - 0.7, 0.2 );
	parent.scale.set( 2, 2, 2 );
	const light = new THREE.RectAreaLight( 0x4080ff, intensity, 4, 10 );
	light.position.set( - 5, 6, 5 );
	light.lookAt( 0, 0, 0 );
	parent.add( light );
	const helper = new RectAreaLightHelper( light, color );
	const scene = new THREE.Scene();
	scene.add( parent, helper );
	scene.updateMatrixWorld();
	const panel = helper.children[ 0 ];
	return {
		power: light.power,
		line: [ ...helper.geometry.attributes.position.array ],
		panel: [ ...panel.geometry.attributes.position.array ],
		lineMatrix: helper.matrixWorld.elements,
		panelMatrix: panel.matrixWorld.elements,
		lineColor: helper.material.color.toArray(),
		panelColor: panel.material.color.toArray(),
		lineFog: helper.material.fog,
		panelFog: panel.material.fog,
		panelBack: panel.material.side === THREE.BackSide
	};

}

console.log( JSON.stringify( {
	tables,
	helpers: { bright: helper( 5 ), dim: helper( 0.5 ), own: helper( 5, 0xff8000 ) }
} ) );
