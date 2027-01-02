// The element, document and window three.js' controls listen on.

// Where the element sits on the page. The Rust ports take element-relative
// positions, so an offset they ought not to see is one three.js must subtract.
export const LEFT = 30;
export const TOP = 20;

class Target {

	constructor() {

		this.listeners = [];
		this.style = { cursor: '', touchAction: '' };

	}

	addEventListener( type, listener ) {

		if ( ! this.listeners.some( ( l ) => l.type === type && l.listener === listener ) ) this.listeners.push( { type, listener } );

	}

	removeEventListener( type, listener ) {

		this.listeners = this.listeners.filter( ( l ) => l.type !== type || l.listener !== listener );

	}

	// A listener removed by an earlier one is not called; one added is not
	// called until the next event.
	dispatch( type, event ) {

		for ( const l of [ ...this.listeners ] ) {

			if ( l.type === type && this.listeners.includes( l ) ) l.listener( event );

		}

	}

}

// Fresh globals for one scenario.
export function createDom( width, height ) {

	const window = new Target();
	const document = new Target();
	const element = new Target();

	Object.assign( window, { pageXOffset: 0, pageYOffset: 0, innerWidth: width, innerHeight: height, devicePixelRatio: 1 } );
	Object.assign( document, {
		documentElement: { clientLeft: 0, clientTop: 0 },
		pointerLockElement: null,
		exitPointerLock: () => dom.requests.push( 'exit' )
	} );
	Object.assign( element, {
		ownerDocument: document,
		getRootNode: () => document,
		setPointerCapture: () => {},
		releasePointerCapture: () => {},
		requestPointerLock: ( { unadjustedMovement } ) => dom.requests.push( unadjustedMovement ? 'lock-unadjusted' : 'lock' )
	} );

	const dom = {
		window, document, element, requests: [],

		resize( width, height ) {

			Object.assign( element, {
				clientWidth: width, clientHeight: height,
				offsetWidth: width, offsetHeight: height,
				offsetLeft: LEFT, offsetTop: TOP,
				getBoundingClientRect: () => ( { left: LEFT, top: TOP, right: LEFT + width, bottom: TOP + height, width, height } )
			} );

		},

		// Bubbles from the element to the window.
		dispatch( type, event ) {

			for ( const target of [ element, document, window ] ) target.dispatch( type, event );

		}
	};
	dom.resize( width, height );

	globalThis.window = window;
	globalThis.document = document;
	return dom;

}
