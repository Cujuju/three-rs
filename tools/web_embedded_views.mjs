// Run from the repository root with THREE_JS_DIR pointing to the pinned checkout.
// node tools/web_embedded_views.mjs
import assert from 'node:assert/strict';
import { checkViewOptions } from './web_view_options.mjs';
import { execFileSync } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const vendor = createRequire( resolve( process.env.THREE_JS_DIR, 'package.json' ) );
const { PNG } = vendor( 'pngjs' );
const { default: puppeteer } = await import( pathToFileURL( vendor.resolve( 'puppeteer' ) ).href );

const target = 'embedded_views';
const cargoOutputLimit = 16 * 1024 * 1024; // JSON for the full workspace dependency graph.
const output = execFileSync( 'cargo', [ '+1.100.1', 'build', '-p', 'three-rs-web',
	'--test', target, '--target', 'wasm32-unknown-unknown', '--message-format=json-render-diagnostics' ],
{ encoding: 'utf8', maxBuffer: cargoOutputLimit } );
const artifact = output.trim().split( '\n' ).map( line => JSON.parse( line ) )
	.find( row => row.target?.name === target && row.executable );
const dist = resolve( 'target/web-probe' );
execFileSync( 'wasm-bindgen', [ '--target', 'web', '--out-dir', dist, '--out-name', target, artifact.executable ] );

const html = `<!doctype html><style>
body { display:flex; margin:0; background:lime }
section { position:relative; width:160px; height:120px }
canvas { display:block; width:100%; height:100% }
</style><section><canvas></canvas></section><section><canvas></canvas></section>`;
const resources = new Map( [
	[ '/', [ 'text/html', html ] ],
	[ '/embedded_views.js', [ 'text/javascript', await readFile( resolve( dist, 'embedded_views.js' ) ) ] ],
	[ '/embedded_views_bg.wasm', [ 'application/wasm', await readFile( resolve( dist, 'embedded_views_bg.wasm' ) ) ] ],
] );
const browser = await puppeteer.launch( {
	headless: true, executablePath: process.env.CHROME || await puppeteer.executablePath(),
	args: [ '--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=swiftshader',
		'--use-vulkan=swiftshader', '--ignore-gpu-blocklist' ],
} );

try {

	const page = await browser.newPage();
	const errors = [];
	page.on( 'pageerror', error => errors.push( String( error ) ) );
	page.on( 'console', message => {

		if ( message.type() === 'error' || /validation error|uncaptured/i.test( message.text() ) ) errors.push( message.text() );

	} );
	await page.setRequestInterception( true );
	page.on( 'request', request => {

		const [ contentType, body ] = resources.get( new URL( request.url() ).pathname ) || [ 'text/plain', '' ];
		return request.respond( { contentType, body } );

	} );
	await page.goto( 'http://localhost/' );
	await page.evaluate( async () => {

		window.api = await import( '/embedded_views.js' );
		await api.default();
		Object.defineProperty( navigator, 'gpu', { value: undefined, configurable: true } );
		try {

			await api.open();
			throw Error( 'missing adapter accepted' );

		} catch ( error ) {

			if ( ! String( error ).includes( 'adapter unavailable' ) ) throw error;

		} finally {

			delete navigator.gpu;

		}
		window.host = await api.open();
		window.canvases = [ ...document.querySelectorAll( 'canvas' ) ];
		// Count bindings owned by these canvases, including window resize.
		window.bindings = new Map();
		for ( const target of [ window, ...canvases ] ) {

			const add = target.addEventListener.bind( target );
			const remove = target.removeEventListener.bind( target );
			const listeners = new Map();
			bindings.set( target, listeners );
			target.addEventListener = ( name, fn, options ) => {

				if ( target !== window || [ 'resize', 'keydown', 'keyup', 'blur' ].includes( name ) ) {

					if ( ! listeners.has( name ) ) listeners.set( name, new Set() );
					listeners.get( name ).add( fn );

				}
				add( name, fn, options );

			};
			target.removeEventListener = ( name, fn, options ) => {

				listeners.get( name )?.delete( fn );
				remove( name, fn, options );

			};

		}
		window.observers = new Set();
		window.ResizeObserver = class extends ResizeObserver {

			observe( element, options ) {

				if ( canvases.includes( element ) ) observers.add( this );
				super.observe( element, options );

			}
			disconnect() {

				observers.delete( this );
				super.disconnect();

			}

		};
		window.tick = () => new Promise( resolve => requestAnimationFrame( resolve ) );
		let release;
		const pending = host.mount( canvases[ 0 ], false, new Promise( resolve => { release = resolve; } ), false );
		await tick();
		pending.dispose();
		release();
		await tick();
		if ( pending.frames() || canvases[ 0 ].getContext( 'webgpu' ).getConfiguration() ) throw Error( 'late mount' );
		pending.free();

	} );

	for ( const width of [ 200, 180 ] ) {

		await page.evaluate( () => {

			window.panels = canvases.map( ( canvas, index ) => host.mount( canvas, index === 1, Promise.resolve(), false ) );

		} );
		await page.waitForFunction( () => panels.every( panel => panel.frames() > 0 ) );
		await page.evaluate( w => {

			for ( const canvas of canvases ) canvas.parentElement.style.width = w + 'px';

		}, width );
		await page.waitForFunction( w => canvases.every( canvas =>
			canvas.width === 2 * w && canvas.height === 240 &&
			canvas.nextElementSibling?.clientWidth === w && canvas.nextElementSibling.textContent === 'label'
		), {}, width );
		const image = PNG.sync.read( Buffer.from( await page.screenshot() ) );
		function pixel( x, y ) {

			const offset = ( y * image.width + x ) * 4;
			return Array.from( image.data.subarray( offset, offset + 3 ) );

		}
		assert.deepEqual( pixel( 5, 5 ), [ 0, 255, 0 ] );
		assert.deepEqual( pixel( width + 5, 5 ), [ 0, 255, 0 ] );
		assert.deepEqual( pixel( width / 2, 60 ), [ 255, 0, 0 ] );
		const [ red, green, blue ] = pixel( width * 1.5, 60 );
		assert.ok( red === 0 && Math.abs( blue - 128 ) <= 1 && Math.abs( green - 128 ) <= 1, 'half-blue over green' );
		await page.evaluate( async w => {

			const [ a, b ] = panels;
			const context = canvas => canvas.getContext( 'webgpu' ).getConfiguration();
			if ( canvases.some( c => context( c ).alphaMode !== 'premultiplied' ) ) throw Error( 'alpha mode' );
			if ( context( canvases[ 0 ] ).device !== context( canvases[ 1 ] ).device ) throw Error( 'separate devices' );
			if ( ! b.pick( w * 1.5, 60 ) || a.pick( w * 1.5, 60 ) ) throw Error( 'wrong pick' );
			const before = panels.map( p => p.frames() );
			await tick();
			await tick();
			if ( a.frames() !== before[ 0 ] || b.frames() <= before[ 1 ] ) throw Error( 'frame scheduling' );
			window.mouseDown = false;
			document.addEventListener( 'mousedown', () => { window.mouseDown = true; }, { once: true } );
			if ( canvases.some( c => c.hasAttribute( 'tabindex' ) ) ) throw Error( 'keys enabled by default' );
			const zoom = a.zoom();
			canvases[ 0 ].dispatchEvent( new WheelEvent( 'wheel', { deltaY: 100, cancelable: true } ) );
			await tick();
			if ( a.zoom() === zoom || b.zoom() !== zoom ) throw Error( 'wheel isolation' );

		}, width );
		const url = await page.evaluate( () => panels[ 0 ].capture() );
		const capture = PNG.sync.read( Buffer.from( url.split( ',' )[ 1 ], 'base64' ) );
		assert.equal( capture.width, width * 2 );
		assert.equal( capture.data[ 3 ], 0 );
		assert.equal( capture.data[ ( 120 * capture.width + width ) * 4 ], 255 );
		let edge = false;
		for ( let i = 0; i < capture.data.length; i += 4 ) {

			const alpha = capture.data[ i + 3 ];
			if ( alpha > 0 && alpha < 255 ) {

				edge = true;
				assert.ok( capture.data[ i ] >= 250 && ! capture.data[ i + 1 ] && ! capture.data[ i + 2 ], 'red MSAA edge without white fringes' );

			}

		}
		assert.ok( edge, 'fractional edge coverage' );
		const beforeDrag = await page.evaluate( () => panels[ 0 ].camera_z() );
		await page.mouse.move( width / 2, 60 );
		await page.mouse.down();
		await page.mouse.move( width / 2 + 20, 60 );
		await page.mouse.up();
		await page.evaluate( async previousZ => {

			if ( ! mouseDown ) throw Error( 'page mousedown suppressed' );
			if ( panels[ 0 ].camera_z() === previousZ ) throw Error( 'drag' );
			if ( observers.size !== panels.length ) throw Error( 'missing observers' );
			for ( const panel of panels ) panel.dispose();
			if ( observers.size ) throw Error( 'leaked observer' );
			for ( const listeners of bindings.values() ) {

				for ( const callbacks of listeners.values() ) if ( callbacks.size ) throw Error( 'leaked listener' );

			}
			const before = panels.map( p => p.frames() );
			for ( const canvas of canvases ) {

				if ( canvas.nextElementSibling || canvas.getContext( 'webgpu' ).getConfiguration() ||
					canvas.hasAttribute( 'tabindex' ) || canvas.style.touchAction ) throw Error( 'incomplete teardown' );
				canvas.dispatchEvent( new WheelEvent( 'wheel', { deltaY: 100 } ) );

			}
			window.dispatchEvent( new Event( 'resize' ) );
			await tick();
			await tick();
			panels.forEach( ( panel, index ) => {

				if ( panel.frames() !== before[ index ] ) throw Error( 'frame after disposal' );
				panel.free();

			} );

		}, beforeDrag );

	}

	await checkViewOptions( page );
	await page.evaluate( () => { window.last = host.mount( canvases[ 0 ], false, Promise.resolve(), false ); } );
	await page.waitForFunction( () => last.frames() > 0 );
	await page.evaluate( () => canvases[ 0 ].getContext( 'webgpu' ).getConfiguration().device.destroy() );
	await page.waitForFunction( () => host.lost() );
	await page.evaluate( () => { last.free(); host.free(); } );
	await page.evaluate( async () => {

		window.recovered = await api.open();
		canvases[ 0 ].style.cssText = 'width:auto;height:auto;margin-left:7px;margin-top:9px';
		window.replacement = recovered.mount( canvases[ 0 ], false, Promise.resolve(), false );

	} );
	await page.waitForFunction( () => replacement.frames() > 0 );
	await page.evaluate( async () => {

		const canvas = canvases[ 0 ];
		const width = canvas.clientWidth;
		await tick();
		await tick();
		if ( canvas.clientWidth !== width || canvas.width !== 2 * width ) throw Error( 'intrinsic resize feedback' );
		const label = canvas.nextElementSibling;
		if ( label.offsetLeft !== canvas.offsetLeft || label.offsetTop !== canvas.offsetTop ) throw Error( 'label offset' );
		replacement.free();
		recovered.free();

	} );
	assert.deepEqual( errors, [] );
	console.log( 'Embedded views passed' );

} finally {

	await browser.close();

}
