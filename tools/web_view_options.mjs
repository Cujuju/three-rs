// Additional cases for the embedded_views browser probe.
export async function checkViewOptions( page ) {

	const viewport = page.viewport();
	await page.evaluate( () => {

		const match = window.matchMedia.bind( window );
		window.resolutions = new Map();
		window.matchMedia = media => {

			const query = match( media );
			if ( ! media.includes( 'resolution:' ) ) return query;
			const add = query.addEventListener.bind( query );
			const remove = query.removeEventListener.bind( query );
			query.addEventListener = ( name, callback, options ) => {

				if ( name === 'change' ) resolutions.set( query, callback );
				add( name, callback, options );

			};
			query.removeEventListener = ( name, callback, options ) => {

				if ( name === 'change' && resolutions.get( query ) === callback ) resolutions.delete( query );
				remove( name, callback, options );

			};
			return query;

		};
		window.restoreMatchMedia = () => { window.matchMedia = match; };
		window.adaptive = host.mount( canvases[ 0 ], false, Promise.resolve(), true );

	} );
	await page.waitForFunction( () => adaptive.frames() > 0 );
	for ( const deviceScaleFactor of [ 2, 1.5 ] ) {

		await page.setViewport( { ...viewport, deviceScaleFactor } );
		// Emulated ratios fire no media query event in Chrome 153 and later. Real zoom does.
		await page.evaluate( () => {

			for ( const query of [ ...resolutions.keys() ] ) query.dispatchEvent( new Event( 'change' ) );

		} );
		await page.waitForFunction( ratio => {

			const canvas = canvases[ 0 ];
			return devicePixelRatio === ratio && canvas.width === Math.floor( canvas.clientWidth * ratio ) &&
				canvas.height === Math.floor( canvas.clientHeight * ratio );

		}, {}, deviceScaleFactor );
		await page.evaluate( () => {

			if ( resolutions.size !== 1 || ! [ ...resolutions.keys() ][ 0 ].matches ) throw Error( 'resolution listener not re-armed' );

		} );

	}
	await page.evaluate( () => {

		const canvas = canvases[ 0 ];
		if ( canvas.tabIndex !== 0 ) throw Error( 'keyboard focus disabled' );
		canvas.focus();
		const x = adaptive.camera_x();
		const arrow = new KeyboardEvent( 'keydown', { key: 'ArrowRight', bubbles: true, cancelable: true } );
		if ( canvas.dispatchEvent( arrow ) || adaptive.camera_x() === x ) throw Error( 'arrow pan' );

		const wheel = () => {

			const before = adaptive.zoom();
			canvas.dispatchEvent( new WheelEvent( 'wheel', { ctrlKey: true, deltaY: 10, cancelable: true } ) );
			return adaptive.zoom() / before;

		};
		window.dispatchEvent( new KeyboardEvent( 'keydown', { key: 'Control', ctrlKey: true } ) );
		const held = wheel();
		window.dispatchEvent( new KeyboardEvent( 'keyup', { key: 'Control' } ) );
		const pinch = wheel();
		if ( ! ( pinch < held && held < 1 ) ) throw Error( 'Ctrl-wheel and pinch scaling' );
		adaptive.free();
		if ( resolutions.size || canvas.hasAttribute( 'tabindex' ) ) throw Error( 'adaptive view leaked bindings' );
		restoreMatchMedia();

	} );
	await page.setViewport( viewport );

	await page.evaluate( () => {

		window.reports = [];
		window.retrying = host.mount( canvases[ 0 ], true, Promise.resolve(), false, reports );

	} );
	await page.waitForFunction( () => retrying.frames() > 0 );
	await page.evaluate( async () => {

		const canvas = canvases[ 0 ];
		const limit = canvas.getContext( 'webgpu' ).getConfiguration().device.limits.maxTextureDimension2D;
		// Change the reported size without notifying ResizeObserver. Only the
		// continuous loop can retry and recover.
		const oversized = async count => {

			let attempts = 0;
			Object.defineProperty( canvas, 'clientWidth', {
				configurable: true,
				get() { attempts ++; return limit + 1; },
			} );
			await tick();
			await tick();
			await tick();
			delete canvas.clientWidth;
			if ( attempts < 2 || reports.length !== count || reports.at( -1 ) !== 'invalid drawing buffer size' ) {

				throw Error( 'frame retry or error deduplication failed: ' + JSON.stringify( reports ) );

			}

		};
		await oversized( 1 );
		const before = retrying.frames();
		await tick();
		if ( retrying.frames() <= before ) throw Error( 'continuous frame did not recover' );
		await oversized( 2 );
		retrying.free();

	} );

}
