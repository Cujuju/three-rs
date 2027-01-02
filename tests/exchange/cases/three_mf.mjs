import { archiveTools } from '../run.mjs';
import { object } from '../describe.mjs';
import { material } from '../materials.mjs';

export const browser = true;
export const binary = true;

const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP438AAAAQBAYDFKhhdAAAAAElFTkSuQmCC';

const CORE = 'http://schemas.microsoft.com/3dmanufacturing/core/2015/02';
const MATERIAL = 'http://schemas.microsoft.com/3dmanufacturing/material/2015/02';
const BEAMS = 'http://schemas.microsoft.com/3dmanufacturing/beamlattice/2017/02';
const BALLS = 'http://schemas.microsoft.com/3dmanufacturing/beamlattice/balls/2020/07';

const relationships = ( ...targets ) => `<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${ targets.map( ( target, i ) => `<Relationship Target="${ target }" Id="rel${ i }" Type="x"/>` ).join( '' ) }</Relationships>`;
const VERTICES = `<vertices>${ [ [ 0, 0, 0 ], [ 10, 0, 0 ], [ 0, 10.1, 0 ], [ 0, 0, 1e1 ] ].map( ( v ) => `<vertex x="${ v[ 0 ] }" y="${ v[ 1 ] }" z="${ v[ 2 ] }"/>` ).join( '' ) }</vertices>`;
// Each triangle is the attributes after its corners.
const triangles = ( ...list ) => `<triangles>${ [ [ 0, 1, 2 ], [ 0, 3, 1 ], [ 1, 3, 2 ], [ 2, 3, 0 ] ].slice( 0, list.length ).map( ( v, i ) => `<triangle v1="${ v[ 0 ] }" v2="${ v[ 1 ] }" v3="${ v[ 2 ] }" ${ list[ i ] }/>` ).join( '' ) }</triangles>`;
const mesh = ( ...list ) => `<mesh>${ VERTICES }${ triangles( ...list ) }</mesh>`;
const solid = ( id, content, attributes = '' ) => `<object id="${ id }" ${ attributes }>${ content }</object>`;
const model = ( resources, items = [ 1 ], attributes = '' ) => `<?xml version="1.0"?><model unit="millimeter" xmlns="${ CORE }" xmlns:m="${ MATERIAL }" xmlns:b="${ BEAMS }" xmlns:bb="${ BALLS }" ${ attributes }><metadata name="Title">t</metadata><resources>${ resources }</resources><build>${ items.map( ( item ) => typeof item === 'number' ? `<item objectid="${ item }"/>` : item ).join( '' ) }</build></model>`;

const BASES = '<basematerials id="5"><base name="red" displaycolor="#FF0000"/><base name="half" displaycolor="#00ff0080"/><base name="odd" displaycolor="green"/></basematerials>';
const COLORS = '<m:colorgroup id="6"><m:color color="#FF0000"/><m:color color="#00FF0080"/><m:color color="nonsense"/><m:color color="#123"/></m:colorgroup>';
const texture = ( attributes ) => `<m:texture2d id="7" path="/3D/Texture/a.png" contenttype="image/png" ${ attributes }/><m:texture2dgroup id="8" texid="7"><m:tex2coord u="0" v="0.1"/><m:tex2coord u="1" v="0"/><m:tex2coord u="0.5" v="1"/></m:texture2dgroup>`;
const lattice = ( attributes, beams, balls = '' ) => `<mesh>${ VERTICES }<b:beamlattice ${ attributes }><b:beams>${ beams.map( ( beam ) => `<b:beam ${ beam }/>` ).join( '' ) }</b:beams>${ balls }</b:beamlattice></mesh>`;

const MODELS = {
	plain: model( solid( 1, mesh( '', '' ) ) ),
	named: model( solid( 1, mesh( '' ), 'name="thing"' ) ),
	item_transform: model( solid( 1, mesh( '' ) ), [ '<item objectid="1" transform="0 1 0 -1 0 0 0 0 2 10 20 30"/>', 1 ] ),
	bad_transform: model( solid( 1, mesh( '' ) ), [ '<item objectid="1" transform=""/>' ] ),
	components: model( solid( 1, mesh( '' ), 'name="part"' ) + solid( 2, '<components><component objectid="1"/><component objectid="1" transform="1 0 0 0 1 0 0 0 1 5 6 7"/></components>', 'name="whole"' ), [ 2, 1 ] ),
	component_before_its_object: model( solid( 1, '<components><component objectid="12"/></components>' ) + solid( 12, mesh( '' ) ) ),
	material_order: model( BASES + solid( 1, mesh( 'p1="2"', 'p1="0"', '', 'p1="1"' ), 'pid="5" pindex="0"' ) ),
	resource_order: model( COLORS + BASES + solid( 1, mesh( 'pid="6" p1="0"', 'pid="5" p1="1"', '', 'pid="6" p1="1"' ) ) ),
	resources_of_another_type: model( '<other id="3"/>' + BASES + solid( 1, mesh( 'pid="5" p1="1"', '' ) ) ),
	object_order: model( solid( 10, mesh( '' ) ) + solid( 2, mesh( '', '' ) ), [ 10, 2 ] ),
	base_materials: model( BASES + solid( 1, mesh( 'pid="5" p1="1"', 'pid="5" p1="0"', 'pid="5"', '' ), 'pid="5" pindex="2" name="n"' ) ),
	metallic: model( '<m:pbmetallicdisplayproperties id="4"><m:pbmetallic name="a" metallicness="1" roughness="0.2"/><m:pbmetallic name="b" roughness="0.4"/></m:pbmetallicdisplayproperties><basematerials id="5"><base name="one" displaycolor="#C0C0C0" displaypropertiesid="4"/><base displaycolor="#C0C0C0" displaypropertiesid="4"/><base name="x" displaycolor="#C0C0C0" displaypropertiesid="9"/></basematerials>' + solid( 1, mesh( 'p1="0"', 'p1="1"', 'p1="2"' ), 'pid="5"' ) ),
	colors: model( COLORS + solid( 1, mesh( 'pid="6" p1="0" p2="1" p3="2"', 'pid="6" p1="1"', 'pid="6"', 'pid="6" p1="9"' ), 'pindex="3"' ) ),
	mixed: model( BASES + COLORS + texture( '' ) + solid( 1, mesh( 'pid="8" p1="0" p2="1" p3="2"', 'pid="6" p1="0"', 'pid="5" p1="0"', '' ) ) ),
	texture: model( texture( 'tilestyleu="mirror" tilestylev="clamp" filter="linear"' ) + solid( 1, mesh( 'pid="8" p1="0" p2="1" p3="2"', 'pid="8" p1="1"' ) ) ),
	texture_nearest: model( texture( 'tilestyleu="none" tilestylev="wrap" filter="nearest"' ) + solid( 1, mesh( 'p1="0" p2="1" p3="2"' ), 'pid="8"' ) + solid( 2, mesh( 'p1="0" p2="1" p3="2"' ), 'pid="8"' ), [ 1, 2 ] ),
	texture_missing: model( texture( '' ).replace( 'texid="7"', 'texid="77"' ) + solid( 1, mesh( 'pid="8" p1="0" p2="1" p3="2"' ) ) ),
	corners_out_of_range: model( solid( 1, mesh( '' ).replace( 'v1="0"', 'v1="-1"' ).replace( 'v2="1"', 'v2="x"' ) ) + COLORS + solid( 2, mesh( 'pid="6" p1="0"' ).replace( 'v1="0"', 'v1="99"' ) ), [ 1, 2 ] ),
	vertex_not_a_number: model( solid( 1, mesh( '' ).replace( 'x="10"', 'x="ten"' ).replace( 'y="10.1"', '' ) ) ),
	extension: model( solid( 1, mesh( '' ) ), [ 1, 1 ], 'xmlns:up="urn:lift" up:by="0.25"' ),
	lattice: model( solid( 1, lattice( 'radius="1" minlength="0.01"', [ 'v1="0" v2="1"', 'v1="1" v2="2" r1="0.5"', 'v1="2" v2="3" r1="0.5" r2="2"', 'v1="0" v2="0"' ] ), 'name="l"' ) ),
	lattice_butt: model( solid( 1, lattice( 'radius="1" minlength="0.01" cap="butt" clippingmode="inside"', [ 'v1="0" v2="1"', 'v1="3" v2="0"' ] ) ) ),
	lattice_balls: model( solid( 1, lattice( 'radius="1" minlength="0.01" cap="butt" bb:ballmode="all" bb:ballradius="1.5"', [ 'v1="0" v2="1"' ], '<bb:balls><bb:ball vindex="0" r="0.5"/><bb:ball vindex="2" r="3"/><bb:ball vindex="3"/></bb:balls>' ) ) ),
	lattice_empty: model( solid( 1, lattice( 'radius="1" minlength="100"', [ 'v1="0" v2="1"' ] ) ) ),
	base_material_out_of_range: model( BASES + solid( 1, mesh( 'pid="5" p1="7"' ) ) ),
	base_material_without_index: model( BASES + solid( 1, mesh( 'pid="5"' ) ) ),
	base_material_without_color: model( '<basematerials id="5"><base name="a"/></basematerials>' + solid( 1, mesh( 'pid="5" p1="0"' ) ) ),
	unused_base_material_without_color: model( '<basematerials id="5"><base name="a"/></basematerials>' + solid( 1, mesh( '' ) ) ),
	metallic_out_of_range: model( '<m:pbmetallicdisplayproperties id="4"/><basematerials id="5"><base name="one" displaycolor="#C0C0C0" displaypropertiesid="4"/></basematerials>' + solid( 1, mesh( 'pid="5" p1="0"' ) ) ),
	color_without_color: model( '<m:colorgroup id="6"><m:color/></m:colorgroup>' + solid( 1, mesh( '' ) ) ),
	item_without_object: model( solid( 1, mesh( '' ) ), [ 3 ] ),
	component_without_object: model( solid( 1, '<components><component objectid="3"/></components>' ) ),
	object_of_itself: model( solid( 1, '<components><component objectid="2"/></components>' ) + solid( 2, '<components><component objectid="1"/></components>' ) ),
	object_without_shape: model( solid( 1, '' ) ),
	no_resources: `<model xmlns="${ CORE }"><build/></model>`,
	no_build: `<model xmlns="${ CORE }"><resources/></model>`,
	other_root: '<svg/>',
};

export const cases = async ( { addon } ) => {

	const { ThreeMFLoader } = await addon( 'loaders/3MFLoader.js' );
	const { zipSync, strToU8 } = await archiveTools( addon );
	const lift = { ns: 'urn:lift', apply( xml, prefix, mesh ) {

		const by = Number( xml.getAttribute( `${ prefix }:by` ) );
		for ( let i = 2; i < mesh.vertices.length; i += 3 ) mesh.vertices[ i ] += by;

	} };
	const parse = ( data ) => {

		const loader = new ThreeMFLoader();
		loader.addExtension( lift );
		const group = loader.parse( data );
		const materials = [];
		group.traverse( ( node ) => {

			if ( ! node.isMesh ) return;
			materials.push( material( node.material ) );
			// The port's materials cannot carry a name from a file.
			if ( node.material.name !== '__DEFAULT' ) node.material.name = '';

		} );
		return { scene: object( group ), materials };

	};

	const zip = ( files ) => zipSync( Object.fromEntries( Object.entries( files ).map( ( [ name, data ] ) => [ name, typeof data === 'string' ? strToU8( data ) : data ] ) ) );
	const pack = ( root, files = {} ) => zip( {
		'[Content_Types].xml': '<Types/>',
		'_rels/.rels': relationships( '/Metadata/thumbnail.png', '/3D/3dmodel.model' ),
		'3D/3dmodel.model': root,
		'3D/_rels/3dmodel.model.rels': relationships( '/3D/Texture/a.png', '/3D/Texture/none.png' ),
		'3D/Texture/a.png': Uint8Array.from( atob( PNG ), ( c ) => c.charCodeAt( 0 ) ),
		...files,
	} );
	const packages = {
		parts: pack( model( solid( 1, '<components><component objectid="21"/></components>' ) ), { '3D/Objects/part.model': model( solid( 21, mesh( '', '' ), 'name="part"' ), [] ) } ),
		no_relationships: zip( { '3D/3dmodel.model': MODELS.plain } ),
		no_model: zip( { '_rels/.rels': relationships( '/3D/3dmodel.model' ) } ),
		other_root_part: zip( { '_rels/.rels': relationships( '/3D/other.model' ), '3D/3dmodel.model': MODELS.plain } ),
		relationship_without_model: zip( { '_rels/.rels': relationships( '/a.png' ), '3D/3dmodel.model': MODELS.plain } ),
		not_a_zip: '<model/>',
		empty: '',
	};
	return [
		...[ 'cube_gears', 'facecolors', 'multipletextures', 'pyramid', 'spinal implant', 'truck', 'variable voronoi', 'vertexcolors', 'volumetric' ]
			.map( ( name ) => ( { name, asset: `models/3mf/${ name }.3mf`, parse } ) ),
		...Object.entries( MODELS ).map( ( [ name, text ] ) => ( { name, input: pack( text ), parse } ) ),
		...Object.entries( packages ).map( ( [ name, input ] ) => ( { name, input, parse } ) ),
	];

};
