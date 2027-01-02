// Seeded random input, for the orders of events nobody thought to script.

const WIDTH = 800;
const HEIGHT = 500;

// mulberry32
export function random( seed ) {

	return () => {

		seed = ( seed + 0x6D2B79F5 ) | 0;
		let t = Math.imul( seed ^ ( seed >>> 15 ), 1 | seed );
		t = ( t + Math.imul( t ^ ( t >>> 7 ), 61 | t ) ) ^ t;
		return ( ( t ^ ( t >>> 14 ) ) >>> 0 ) / 4294967296;

	};

}

// `count` events from pointers of one `type`, at most `pointers` down at a
// time, with `others` (functions of the generator that return a step) mixed
// in. Every pointer still down is released at the end.
export function randomSteps( { seed, count, type = 'mouse', pointers = 1, buttons = [ 'left', 'middle', 'right' ], others = [] } ) {

	const next = random( seed );
	const pick = ( list ) => list[ Math.floor( next() * list.length ) ];
	const down = new Map();
	const steps = [];
	const at = () => ( { x: Math.round( next() * WIDTH ), y: Math.round( next() * HEIGHT ) } );
	// Near where the pointer was, as a drag is.
	const near = ( { x, y } ) => ( { x: x + Math.round( ( next() - 0.5 ) * 120 ), y: y + Math.round( ( next() - 0.5 ) * 120 ) } );

	for ( let i = 0; i < count; i ++ ) {

		const r = next();
		if ( r < 0.2 && down.size < pointers ) {

			const id = [ 1, 2, 3 ].find( ( n ) => ! down.has( n ) );
			const event = { id, type, button: type === 'mouse' ? pick( buttons ) : 'left', ...at() };
			down.set( id, event );
			steps.push( [ 'down', event ] );

		} else if ( r < 0.6 && down.size > 0 ) {

			const id = pick( [ ...down.keys() ] );
			const event = { ...down.get( id ), ...near( down.get( id ) ) };
			down.set( id, event );
			steps.push( [ 'move', event ] );

		} else if ( r < 0.7 && down.size > 0 ) {

			const id = pick( [ ...down.keys() ] );
			steps.push( [ 'up', down.get( id ) ] );
			down.delete( id );

		} else if ( others.length > 0 ) {

			steps.push( pick( others )( next ) );

		}

	}

	for ( const event of down.values() ) steps.push( [ 'up', event ] );
	return steps;

}

export const wheel = ( next ) => [ 'wheel', {
	x: Math.round( next() * WIDTH ), y: Math.round( next() * HEIGHT ),
	dy: Math.round( ( next() - 0.5 ) * 240 ), mode: next() < 0.8 ? 'pixel' : 'line'
} ];
export const render = () => [ 'render' ];
export const update = () => [ 'update' ];
export const set = ( field, ...values ) => ( next ) => [ 'set', { field, value: values[ Math.floor( next() * values.length ) ] } ];
export const frame = () => [ 'wait', { ms: 16, frame: true } ];
