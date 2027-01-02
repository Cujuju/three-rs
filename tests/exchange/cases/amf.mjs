import { archiveTools } from '../run.mjs';
import { numbers, object } from '../describe.mjs';

export const browser = true;
export const binary = true;

const MESH = `<mesh><vertices>
	<vertex><coordinates><x>0</x><y>0</y><z>0</z></coordinates></vertex>
	<vertex><coordinates><x> 1.5 </x><y>0</y><z>0.1</z></coordinates></vertex>
	<vertex><coordinates><x>0</x><y>1e1</y><z/></coordinates></vertex></vertices>
	<volume><metadata type="name">v</metadata><triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle><triangle><v1>2</v1><v2>1</v2><v3>0</v3></triangle></volume></mesh>`;
const NORMALS = MESH.replaceAll( '</vertex>', '<normal><nx>0</nx><ny>0.6</ny><nz>0.8</nz></normal></vertex>' );
const amf = ( body, attributes = '' ) => `<?xml version="1.0" encoding="utf-8"?>\n<amf ${ attributes }>${ body }</amf>`;
const solid = ( body, id = 1 ) => `<object id="${ id }">${ body }</object>`;
const color = ( ...channels ) => `<color>${ channels.map( ( v, i ) => `<${ 'rgba'[ i ] }>${ v }</${ 'rgba'[ i ] }>` ).join( '' ) }</color>`;

// Names are left out: the port's materials cannot carry one from a file.
const phong = ( { color, opacity, transparent, flatShading } ) => ( { color: numbers( color.toArray() ), opacity, transparent, flatShading } );

const SYNTHETIC = {
	plain: amf( solid( MESH ) ),
	normals_and_inches: amf( solid( NORMALS ), 'unit="Inch"' ),
	...Object.fromEntries( [ 'feet', 'meter', 'micron', 'millimeter', 'parsec' ].map( ( unit ) => [ unit, amf( solid( MESH ), `unit="${ unit }"` ) ] ) ),
	metadata: amf( `<metadata type="name">Part</metadata><metadata type="author">Someone</metadata><metadata>x</metadata>${ solid( `<metadata type="name">thing</metadata>${ MESH }` ) }` ),
	material: amf( `<material id="7"><metadata type="name">red</metadata>${ color( 1, 0.25, 0.5 ) }</material>${ solid( MESH.replace( '<volume>', '<volume materialid="7">' ) ) }` ),
	material_alpha: amf( `<material id="7">${ color( 1, 0.25, 0.5, 0.75 ) }</material>${ solid( MESH.replace( '<volume>', '<volume materialid="7">' ) ) }` ),
	material_opaque_alpha: amf( `<material id="7">${ color( 1, 0, 0, 1 ) }</material>${ solid( MESH.replace( '<volume>', '<volume materialid="7">' ) ) }` ),
	material_two_colors: amf( `<material id="7">${ color( 1, 0, 0, 0.5 ) }${ color( 0, 1 ) }</material>${ solid( MESH.replace( '<volume>', '<volume materialid="7">' ) ) }` ),
	material_unknown: amf( solid( MESH.replace( '<volume>', '<volume materialid="9">' ) ) ),
	object_color: amf( solid( `${ MESH }${ color( 0.1, 0.2, 0.3, 0.4 ) }${ MESH }` ) ),
	object_order: amf( [ 10, 'b', 2, 'a', 2 ].map( ( id, i ) => solid( `<metadata type="name">o${ i }</metadata>`, id ) ).join( '' ) ),
	two_vertices_lists: amf( solid( MESH.replace( '</vertices>', '</vertices><vertices><vertex><coordinates><x>1</x><y>2</y><z>3</z></coordinates></vertex></vertices>' ) ) ),
	bad_number: amf( solid( MESH.replace( '1e1', '1e1x' ) ) ),
	empty: amf( '' ),
	upper_case_root: amf( '' ).replaceAll( 'amf', 'AMF' ),
	object_without_id: amf( `<object>${ MESH }</object>` ),
	material_without_id: amf( '<material/>' ),
	missing_axis: amf( solid( MESH.replace( '<z>0</z>', '' ) ) ),
	missing_corner: amf( solid( MESH.replace( '<v3>2</v3>', '' ) ) ),
	other_root: '<svg/>',
	no_bytes: '',
};

export const cases = async ( { addon } ) => {

	const { AMFLoader } = await addon( 'loaders/AMFLoader.js' );
	const { zipSync, strToU8 } = await archiveTools( addon );
	const parse = ( data ) => {

		const group = new AMFLoader().parse( data );
		const materials = [];
		group.traverse( ( node ) => {

			if ( ! node.isMesh ) return;
			materials.push( phong( node.material ) );
			node.material.name = '';

		} );
		return { scene: object( group ), materials, userData: group.userData };

	};

	const document = strToU8( SYNTHETIC.metadata );
	const zips = {
		zip: zipSync( { 'readme.txt': strToU8( 'x' ), 'dir/part.AMF': document } ),
		zip_stored: zipSync( { 'part.amf': [ document, { level: 0 } ] }, { comment: 'a comment' } ),
		zip_other_name: zipSync( { 'a.txt': strToU8( 'x' ), 'b.xml': document } ),
		zip_two_documents: zipSync( { 'b.amf': document, 'a.amf': strToU8( SYNTHETIC.plain ) } ),
		zip_empty: zipSync( {} ),
		zip_cut_short: zipSync( { 'part.amf': document } ).slice( 0, - 30 ),
	};
	return [
		{ name: 'rook', asset: 'models/amf/rook.amf', parse },
		...Object.entries( { ...SYNTHETIC, ...zips } ).map( ( [ name, input ] ) => ( { name, input, parse } ) ),
	];

};
