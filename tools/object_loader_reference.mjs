// node tools/object_loader_reference.mjs <three.js checkout at 5f610f5> > tests/fixtures/loaders/object.json
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';

const T = await import(pathToFileURL(resolve(process.argv[2], 'src/Three.js')));
function named(uuid, object) {
  object.uuid = uuid;
  return object;
}
const scene = named('scene', new T.Scene());
scene.background = new T.Color(0x335577);
const group = named('group', new T.Group());
group.position.set(3, 4, 5);
group.rotation.set(0.1, 0.3, -0.2, 'YXZ');
group.scale.set(-2, 3, 4);
group.layers.enableAll();
group.userData = { label: 'fixture' };
const texture = named('pixel', new T.DataTexture(new Uint8Array([255, 128, 0, 255]), 1, 1));
texture.source.uuid = 'image';
const material = named('paint', new T.MeshStandardMaterial({ map: texture, roughness: 0.3 }));
const basic = named('basic', new T.MeshBasicMaterial({ map: texture }));
const box = named('box', new T.BoxGeometry(2, 3, 4, 2));
const a = named('a', new T.Mesh(box, material));
a.name = 'first';
a.position.set(1, 2, 3);
a.castShadow = a.receiveShadow = true;
a.layers.set(5);
const b = named('b', new T.Mesh(box, [basic, material, basic]));
b.matrixAutoUpdate = false;
b.matrix.makeTranslation(7, 8, 9);
b.visible = b.frustumCulled = false;
b.renderOrder = 2;
b.layers.enable(31);
const triangle = named('triangle', new T.BufferGeometry());
triangle.setAttribute('position', new T.Float32BufferAttribute([0,0,0, 1,0,0, 0,1,0], 3));
triangle.setIndex([0,1,2]);
group.add(a, b, named('c', new T.Mesh(triangle, material)));
const eye = named('eye', new T.PerspectiveCamera(65, 0.75, 0.2, 500));
eye.zoom = 2;
eye.filmGauge = 24;
eye.filmOffset = 2;
const sun = named('sun', new T.DirectionalLight(0xffcc88, 3));
sun.target = a;
sun.shadow.bias = -0.01;
const point = named('point', new T.PointLight(0xffeeff, 2, 8, 1));
named('sun-camera', sun.shadow.camera);
named('point-camera', point.shadow.camera);
scene.add(group, eye, named('ortho', new T.OrthographicCamera(-4,4,3,-3)), sun,
  point, named('ambient', new T.AmbientLight(0x555555, 0.5)));
scene.updateMatrixWorld();
const input = scene.toJSON();
input.materials.push({ uuid: 'paint', type: 'InvalidMaterial' });
const loaded = new T.ObjectLoader().parse(input);
loaded.updateMatrixWorld();
const get = uuid => loaded.getObjectByProperty('uuid', uuid);
assert.equal(get('a').material, get('b').material[1]);
assert.equal(get('a').material, get('c').material);
assert.equal(get('a').geometry, get('b').geometry);
assert.equal(get('a').material.map, get('b').material[0].map);
assert.equal(get('sun').target, get('a'));
const camera = get('eye');
camera.coordinateSystem = T.WebGPUCoordinateSystem;
camera.updateProjectionMatrix();
const projection = camera.projectionMatrix.toArray();
const world = {};
loaded.traverse(node => { world[node.uuid] = node.matrixWorld.toArray(); });

// Supply only the DOM image events. ObjectLoader and ImageLoader resolve URLs,
// share sources and notify the real loading managers.
const pending = [];
globalThis.document = {
  createElementNS(_, tag) {
    assert.equal(tag, 'img');
    const image = new EventTarget();
    pending.push(image);
    return image;
  }
};
const dataURL = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP438DwHwAGgAJ/EEwb4QAAAABJRU5ErkJggg==';
const resources = {
  images: [{ uuid: 'file', url: 'pixel.png' }, { uuid: 'embedded', url: dataURL }],
  textures: [
    { uuid: 'first', image: 'file', unpackAlignment: 4 },
    { uuid: 'second', image: 'file', flipY: false, minFilter: T.NearestFilter },
    { uuid: 'third', image: 'embedded' }
  ]
};
const events = [];
const manager = new T.LoadingManager(
  () => events.push(['load']),
  (url, loaded, total) => events.push(['progress', url, loaded, total]),
  url => events.push(['error', url])
);
manager.setURLModifier(url => url === 'maps/pixel.png' ? 'missing.png' : url);
const loader = new T.ObjectLoader(manager).setResourcePath('maps/');
const images = loader.parseImages(resources.images);
const { first, second, third } = loader.parseTextures(resources.textures, images);
assert.notEqual(first, second);
assert.equal(first.source, second.source);
assert.notEqual(first.source, third.source);
assert.deepEqual(pending.map(image => image.src), ['missing.png', dataURL]);
pending[0].dispatchEvent(new Event('error'));
pending[1].dispatchEvent(new Event('load'));
const { flipY, generateMipmaps, minFilter, magFilter } = first;
resources.defaults = { flipY, generateMipmaps, minFilter, magFilter };
resources.events = events;
console.log(JSON.stringify({ input, world, projection, vertices: get('a').geometry.attributes.position.count, resources }, null, 2));
