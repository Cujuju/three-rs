// Chrome flags that select the software WebGPU adapter. On Windows, Chrome 153
// finds no adapter with the Vulkan flags that tools/web_gate.mjs uses.
export const SWIFTSHADER = [
	'--enable-unsafe-webgpu', '--ignore-gpu-blocklist',
	...( process.platform === 'win32' ? [ '--use-webgpu-adapter=swiftshader' ] :
		[ '--enable-features=Vulkan', '--use-angle=swiftshader', '--use-vulkan=swiftshader' ] ),
];
