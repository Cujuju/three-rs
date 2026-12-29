// node tools/material_reference.mjs <three.js checkout at 5f610f5> > tests/fixtures/material.json
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const T = await import(pathToFileURL(resolve(process.argv[2], 'src/Three.js')));
const material = new T.Material();

function snapshot() {
  const data = material.toJSON();
  delete data.uuid;
  return data;
}

const defaults = snapshot();
Object.assign(material, {
  name: 'paint', blending: T.CustomBlending, side: T.DoubleSide, shadowSide: T.BackSide,
  vertexColors: true, opacity: 0.25, transparent: true,
  blendSrc: T.DstAlphaFactor, blendDst: T.DstColorFactor, blendEquation: T.ReverseSubtractEquation,
  blendSrcAlpha: T.OneFactor, blendDstAlpha: T.ZeroFactor, blendEquationAlpha: T.MaxEquation,
  blendAlpha: 0.5, depthFunc: T.GreaterDepth, depthTest: false, depthWrite: false, colorWrite: false,
  clipIntersection: true, clipShadows: true, stencilWriteMask: 19, stencilFunc: T.NotEqualStencilFunc,
  stencilRef: 11, stencilFuncMask: 23, stencilFail: T.InvertStencilOp,
  stencilZFail: T.IncrementWrapStencilOp, stencilZPass: T.ReplaceStencilOp, stencilWrite: true,
  polygonOffset: true, polygonOffsetFactor: -1.5, polygonOffsetUnits: 2,
  dithering: true, alphaTest: 0.125, alphaHash: true, alphaToCoverage: true, premultipliedAlpha: true,
  forceSinglePass: true, allowOverride: false, visible: false, toneMapped: false, userData: { finish: 'matte' }
});
material.blendColor.setHex(0x123456);
console.log(JSON.stringify({ defaults, customized: snapshot() }, null, 2));
