import { array, number, numbers } from './describe.mjs';

// Runs `parse` with a `TextureLoader`, and `others`, that load nothing: the
// request, which is what the format loaders decide, is left on the texture.
export function recordRequests( three, parse, ...others ) {

	const blobs = [];
	const { Blob } = globalThis;
	const { createObjectURL } = URL;
	const loaders = [ three.TextureLoader, ...others ].map( ( { prototype } ) => ( { prototype, load: prototype.load } ) );
	globalThis.Blob = class {

		constructor( parts, { type } ) {

			Object.assign( this, { bytes: parts[ 0 ], type } );

		}

	};
	URL.createObjectURL = ( blob ) => `blob:${ blobs.push( blob ) - 1 }`;
	const record = function ( url ) {

		url = this.manager.resolveURL( this.path === undefined ? url : this.path + url );
		const texture = new three.Texture();
		const embedded = ( type, bytes ) => ( { type, bytes: array( new Uint8Array( bytes ) ) } );
		if ( url.startsWith( 'blob:' ) ) {

			const { type, bytes } = blobs[ url.slice( 5 ) ];
			texture.requested = embedded( type, bytes );

		} else if ( url.startsWith( 'data:' ) ) {

			const [ , type, base64 ] = url.match( /^data:(.*);base64,(.*)$/ );
			texture.requested = embedded( type, Uint8Array.from( atob( base64 ), ( c ) => c.charCodeAt( 0 ) ) );

		} else texture.requested = url;
		return texture;

	};

	for ( const { prototype } of loaders ) prototype.load = record;
	try {

		return parse();

	} finally {

		globalThis.Blob = Blob;
		URL.createObjectURL = createObjectURL;
		for ( const { prototype, load } of loaders ) prototype.load = load;

	}

}

function texture( t ) {

	// What stands for an image that is not there is left out.
	return t && t.requested !== undefined ? {
		request: t.requested,
		transform: numbers( [ t.offset.x, t.offset.y, t.repeat.x, t.repeat.y ] ),
		wrap: [ t.wrapS, t.wrapT ],
		filters: [ t.magFilter, t.minFilter ],
		mipmaps: t.generateMipmaps,
		srgb: t.colorSpace === 'srgb',
	} : null;

}

// The fields the format loaders set; null for those a type does not have.
export function material( m ) {

	const color = ( c ) => c ? numbers( [ c.r, c.g, c.b ].map( Number ) ) : null;
	const field = ( v ) => v === undefined ? null : number( v );
	return {
		type: m.type,
		name: m.name || '',
		color: color( m.color ),
		opacity: number( Number( m.opacity ) ),
		transparent: m.transparent,
		vertexColors: m.vertexColors,
		flatShading: m.flatShading === true,
		emissive: color( m.emissive ),
		emissiveIntensity: field( m.emissiveIntensity ),
		reflectivity: field( m.reflectivity ),
		bumpScale: field( m.bumpScale ),
		specular: color( m.specular ),
		shininess: field( m.shininess ),
		roughness: field( m.roughness ),
		metalness: field( m.metalness ),
		displacement: m.displacementMap ? {
			map: texture( m.displacementMap ),
			scale: field( m.displacementScale ),
			bias: field( m.displacementBias ),
		} : undefined,
		maps: [ m.map, m.aoMap, m.bumpMap, m.normalMap, m.emissiveMap, m.specularMap, m.alphaMap ].map( texture ),
	};

}
