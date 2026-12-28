// node tools/material_loader_reference.mjs <three.js checkout at 5f610f5> > tests/fixtures/loaders/material.json
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const T = await import(pathToFileURL(resolve(process.argv[2], 'src/Three.js')));
const types = [
  'MeshBasic', 'MeshStandard', 'MeshPhysical', 'MeshPhong', 'MeshLambert',
  'MeshToon', 'MeshMatcap', 'MeshNormal', 'MeshDepth', 'LineBasic',
  'LineDashed', 'Sprite', 'Points', 'Shadow'
];
const loader = new T.MaterialLoader().setTextures({ shared: new T.Texture(), sky: new T.CubeTexture() });
const defaults = types.map(name => {
  const material = loader.parse({ type: name + 'Material' });
  material.uuid = name;
  return material.toJSON();
});
// Store fields common to every toJSON document only once.
const common = Object.fromEntries(Object.entries(defaults[0]).filter(([key, value]) =>
  defaults.every(row => JSON.stringify(row[key]) === JSON.stringify(value))));
for (const row of defaults) for (const key in common) delete row[key];

function sample(input) {
  const m = loader.parse(input);
  return {
    input, color: m.color.toArray(), roughness: m.roughness, metalness: m.metalness,
    normalScale: m.normalScale.toArray(), vertexColors: m.vertexColors,
    ior: m.ior, clearcoat: m.clearcoat, transmission: m.transmission,
    shared: m.map === loader.textures.shared && m.map === m.normalMap,
    environment: m.envMap === loader.textures.sky, missing: m.alphaMap === null
  };
}
const maps = { map: 'shared', normalMap: 'shared', envMap: 'sky', alphaMap: 'missing' };
const standard = sample({
  type: 'MeshStandardMaterial', ...maps, color: 0x708090, roughness: 0.25,
  metalness: 0.75, normalScale: -2, vertexColors: 2
});
const physical = sample({
  type: 'MeshPhysicalMaterial', ...maps, color: 0xff8040, reflectivity: 0.75,
  clearcoat: 0.625, transmission: 0.375, normalScale: [1, -1], vertexColors: 0,
  clearcoatNormalMap: 'shared', clearcoatNormalScale: [0.5, -0.5],
  iridescenceIOR: 1.4, iridescenceThicknessRange: [90, 430],
  envMapRotation: [0.1, 0.2, 0.3, 'YZX'], attenuationDistance: 5
});
const errors = [
  null,
  { type: 'MeshStandardMaterial', envMapRotation: null },
  { type: 'MeshPhysicalMaterial', clearcoatNormalScale: null },
  { type: 'MeshBasicMaterial', clippingPlanes: {} }
];
for (const input of errors) {
  try {
    loader.parse(input);
  } catch (error) {
    if (error instanceof TypeError) continue;
    throw error;
  }
  throw new Error('Expected a MaterialLoader TypeError');
}
console.log(JSON.stringify({ common, defaults, standard, physical, errors }, null, 2));
