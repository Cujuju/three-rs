// Runs one format's cases, under node or in a page.

const hex = ( bytes ) => Array.from( bytes, ( b ) => b.toString( 16 ).padStart( 2, '0' ) ).join( '' );
const decode = ( bytes ) => new TextDecoder( 'utf-8', { ignoreBOM: true } ).decode( bytes );

// Resolves to the oracle, and why three rejected what it did.
export async function run( { binary, cases }, vendor ) {

	// Warnings about skipped input are noise here.
	console.warn = () => {};

	const oracle = {}, reasons = {};
	for ( const { name, asset, file, input, options = {}, parse } of await cases( vendor ) ) {

		const bytes = asset ? await vendor.asset( asset )
			: file ? vendor.file( file )
			: typeof input === 'string' ? new TextEncoder().encode( input ) : new Uint8Array( input );
		const data = binary ? new Uint8Array( bytes ).buffer : decode( bytes );
		const entry = asset ? { asset } : file ? { file } : binary ? { hex: hex( bytes ) } : { text: input };
		entry.options = options;

		const { error } = console;
		let rejected = false;
		console.error = ( ...args ) => {

			rejected = true;
			reasons[ name ] = args.join( ' ' );

		};

		let want;
		try {

			want = await parse( data, options );

		} catch ( e ) {

			reasons[ name ] = e.message;
			rejected = true;

		} finally {

			console.error = error;

		}

		if ( rejected ) entry.rejected = true;
		else entry.want = want;
		oracle[ name ] = entry;

	}

	return { oracle, reasons };

}

// ZIP stores local time. Pin the calendar date so regenerating a case is stable.
export async function archiveTools( addon ) {

	const { zipSync, strToU8 } = await addon( 'libs/fflate.module.js' );
	const mtime = new Date( 2000, 0, 1 );
	return { strToU8, zipSync: ( files, options ) => zipSync( files, { mtime, ...options } ) };

}
