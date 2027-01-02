import { number, numbers } from './describe.mjs';

const texture = ( t ) => t ? {
	transform: numbers( [ t.offset.x, t.offset.y, t.repeat.x, t.repeat.y ] ),
	wrap: [ t.wrapS, t.wrapT ],
	filters: [ t.magFilter, t.minFilter ],
	mipmaps: t.generateMipmaps,
	srgb: t.colorSpace === 'srgb',
} : null;

// The fields the format loaders set; null for those a type does not have.
export function material( m ) {

	const field = ( v ) => v === undefined ? null : number( v );
	return {
		type: m.type,
		color: numbers( m.color ),
		opacity: number( m.opacity ),
		transparent: m.transparent,
		vertexColors: m.vertexColors,
		flatShading: m.flatShading === true,
		shininess: field( m.shininess ),
		roughness: field( m.roughness ),
		metalness: field( m.metalness ),
		map: texture( m.map ),
	};

}
