import { number, numbers } from './describe.mjs';

export function light( o ) {

	const out = { color: numbers( o.color ), intensity: number( o.intensity ), castShadow: o.castShadow };
	if ( o.isPointLight || o.isSpotLight ) Object.assign( out, { distance: number( o.distance ), decay: number( o.decay ) } );
	if ( o.isSpotLight ) Object.assign( out, { angle: number( o.angle ), penumbra: number( o.penumbra ) } );
	if ( o.target ) out.target = numbers( o.target.position );
	return out;

}

export function skin( o ) {

	return {
		bindMatrix: numbers( o.bindMatrix.elements ),
		bones: Array.from( o.skeleton.bones, ( bone ) => bone ? bone.name : '' ),
		boneInverses: o.skeleton.boneInverses.map( ( m ) => numbers( m.elements ) ),
	};

}
