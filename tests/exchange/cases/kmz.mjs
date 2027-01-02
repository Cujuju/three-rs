import { archiveTools } from '../run.mjs';
import { recordRequests } from '../materials.mjs';
import { describe } from './collada.mjs';

export const browser = true;
export const binary = true;

const dae = ( name, image = 'a.png' ) => `<COLLADA xmlns="http://www.collada.org/2005/11/COLLADASchema" version="1.4.1"><asset/>
<library_images><image id="i"><init_from>${ image }</init_from></image></library_images>
<library_effects><effect id="e"><profile_COMMON><technique><lambert><diffuse><texture texture="i"/></diffuse></lambert></technique></profile_COMMON></effect></library_effects>
<library_materials><material id="mat"><instance_effect url="#e"/></material></library_materials>
<library_geometries><geometry id="g"><mesh><source id="p"><float_array>0 0 0 1 0 0 0 1 0</float_array><technique_common><accessor stride="3"/></technique_common></source><vertices id="v"><input semantic="POSITION" source="#p"/></vertices><triangles count="1" material="m"><input semantic="VERTEX" source="#v" offset="0"/><p>0 1 2</p></triangles></mesh></geometry></library_geometries>
<library_visual_scenes><visual_scene id="s" name="${ name }"><node id="n"><instance_geometry url="#g"><bind_material><technique_common><instance_material symbol="m" target="#mat"/></technique_common></bind_material></instance_geometry></node></visual_scene></library_visual_scenes>
<scene><instance_visual_scene url="#s"/></scene></COLLADA>`;
const kml = ( content ) => `<?xml version="1.0"?><kml xmlns="http://www.opengis.net/kml/2.2">${ content }</kml>`;
const link = ( href ) => `<Placemark><name>x</name><Model><Link><href>${ href }</href></Link></Model></Placemark>`;

const PNG = Uint8Array.from( atob( 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP438AAAAQBAYDFKhhdAAAAAElFTkSuQmCC' ), ( c ) => c.charCodeAt( 0 ) );

const PACKAGES = {
	linked: { 'doc.kml': kml( `<Document><Icon><href>x</href></Icon>${ link( 'models/b.dae' ) }${ link( 'a.dae' ) }</Document>` ), 'a.dae': dae( 'first' ), 'models/b.dae': dae( 'second' ), 'models/a.png': PNG },
	image_not_in_the_archive: { 'doc.kml': kml( link( 'a.dae' ) ), 'a.dae': dae( 'first', '../b.png' ), 'b.png': PNG },
	no_kml: { 'a.txt': 'x', 'models/A.DAE': dae( 'first' ), 'b.dae': dae( 'second' ), 'a.png': PNG, 'x/a.png': 'two' },
	kml_without_model: { 'doc.kml': kml( '<Placemark/>' ), 'a.dae': dae( 'first' ) },
	model_missing: { 'doc.kml': kml( link( 'none.dae' ) ), 'a.dae': dae( 'first' ) },
	nothing: { 'a.txt': 'x' },
};

export const cases = async ( { addon, three } ) => {

	const { KMZLoader } = await addon( 'loaders/KMZLoader.js' );
	const { zipSync, strToU8 } = await archiveTools( addon );
	const parse = ( data ) => {

		const collada = recordRequests( three, () => new KMZLoader().parse( data ) );
		// The port gives no URL to an image that is in the archive.
		collada.scene.traverse( ( { material } ) => material && [ material ].flat().forEach( ( { map } ) => {

			if ( map && map.requested.bytes ) delete map.requested;

		} ) );
		return describe( collada );

	};
	const zip = ( files ) => zipSync( Object.fromEntries( Object.entries( files ).map( ( [ name, data ] ) => [ name, typeof data === 'string' ? strToU8( data ) : data ] ) ) );
	return [
		{ name: 'Box', asset: 'models/kmz/Box.kmz', parse },
		...Object.entries( PACKAGES ).map( ( [ name, files ] ) => ( { name, input: zip( files ), parse } ) ),
	];

};
