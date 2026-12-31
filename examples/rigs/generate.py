"""Original jointed cutouts, under the repository MIT licence. Run with Python 3.10+ and THREE_JS_DIR set to r187.

Textures embedded from three.js r187 examples/textures/ktx2/
2d_etc1s.ktx2 and 2d_uastc.ktx2 (three.js authors, MIT, see THREE-LICENSE.txt).
"""
import base64
import json
import os
from pathlib import Path
from struct import pack

BYTE, UNSIGNED_BYTE, FLOAT = 5120, 5121, 5126
SNORM = 127
SHOULDER = (30, 20)
ROOT = (255, 0, 0, 0)
BLEND = (31, 48, 16, 160)
HAND = (0, 255, 0, 0)
VENDOR = Path(os.environ['THREE_JS_DIR']) / 'examples/textures/ktx2'


def model(name, ears, texture):
    vertices = []

    def panel(left, bottom, right, top, start=ROOT, end=ROOT):
        for u, v in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)]:
            vertices.append(((left, right)[u], (bottom, top)[v], u, 1 - v, (start, end)[u]))

    for side in (-1, 1):
        x = side * 16
        panel(x - 9, -81, x + 9, -42)
        if ears:
            panel(x - 6, 57, x + 6, 82)
    if not ears:
        panel(-4, 57, 4, 74)
        panel(-10, 74, 10, 84)
    panel(-30, -42, 30, 28)
    panel(-35, 28, 35, 57)
    panel(-46, -22, -30, 28)
    body_count = len(vertices)
    panel(30, 12, 54, 28, ROOT, BLEND)
    panel(54, 12, 68, 28, BLEND, BLEND)
    panel(68, 12, 78, 28, BLEND, HAND)
    hand_start = len(vertices)
    panel(78, 7, 96, 33, HAND, HAND)

    # Four-byte aligned attributes, including padding after BYTE VEC3.
    data = bytearray()
    for x, y, u, v, weights in vertices:
        data += pack('<4b4b2f4B4B', x, y, 0, 0, 0, 0, SNORM, 0,
                     u, v, 0, 1, 2, 3, *weights)
    stride = len(data) // len(vertices)
    views = [dict(buffer=0, byteLength=len(data), byteStride=stride)]

    def field(offset, component, shape, **kwargs):
        return dict(bufferView=0, byteOffset=offset, componentType=component, type=shape, **kwargs)

    attributes = dict(
        POSITION=field(0, BYTE, 'VEC3', normalized=True),
        NORMAL=field(4, BYTE, 'VEC3', normalized=True),
        TEXCOORD_0=field(8, FLOAT, 'VEC2'),
        JOINTS_0=field(16, UNSIGNED_BYTE, 'VEC4'),
        WEIGHTS_0=field(20, UNSIGNED_BYTE, 'VEC4', normalized=True),
    )

    def surface(first, end, material):
        fields = {}
        for key, field_layout in attributes.items():
            accessor = field_layout.copy()
            accessor['byteOffset'] += stride * first
            accessor['count'] = end - first
            if key == 'POSITION':
                xs, ys, *_ = zip(*vertices[first:end])
                accessor.update(min=[min(xs), min(ys), 0], max=[max(xs), max(ys), 0])
            fields[key] = len(accessors)
            accessors.append(accessor)
        return dict(attributes=fields, material=material)

    accessors = []
    parts = [surface(0, body_count, 0), surface(body_count, hand_start, 1),
             surface(hand_start, len(vertices), 1)]
    shoulder = [value / SNORM for value in SHOULDER] + [0]
    bind_start = len(data)
    for x, y, z in [[0, 0, 0], shoulder, shoulder, shoulder]:
        data += pack('<16f', 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1)
    views.append(dict(buffer=0, byteOffset=bind_start, byteLength=len(data) - bind_start))
    inverses = len(accessors)
    accessors.append(dict(bufferView=1, componentType=FLOAT, type='MAT4', count=4))
    image = (VENDOR / texture).read_bytes()
    image_view = len(views)
    views.append(dict(buffer=0, byteOffset=len(data), byteLength=len(image)))
    data += image
    required = ['KHR_mesh_quantization', 'KHR_texture_basisu']
    uri = 'data:application/octet-stream;base64,' + base64.b64encode(data).decode()
    asset = dict(
        asset=dict(version='2.0'), extensionsRequired=required,
        extensionsUsed=required + ['KHR_materials_emissive_strength'],
        buffers=[dict(byteLength=len(data), uri=uri)], bufferViews=views, accessors=accessors,
        images=[dict(bufferView=image_view, mimeType='image/ktx2')],
        textures=[dict(extensions=dict(KHR_texture_basisu=dict(source=0)))],
        materials=[dict(doubleSided=True, emissiveFactor=[0.14, 0.025, 0.0],
                        extensions=dict(KHR_materials_emissive_strength=dict(emissiveStrength=2)),
                        pbrMetallicRoughness=dict(baseColorTexture=dict(index=0), metallicFactor=0)),
                   dict(doubleSided=True, pbrMetallicRoughness=dict(metallicFactor=0))],
        meshes=[dict(primitives=parts)],
        skins=[dict(joints=[0, 1, 2, 3], skeleton=0, inverseBindMatrices=inverses)],
        nodes=[dict(name='Body', children=[1, 2, 3]), dict(name='Shoulder', translation=shoulder),
               dict(name='Inner', translation=shoulder), dict(name='Outer', translation=shoulder),
               dict(name=name, mesh=0, skin=0)],
        scenes=[dict(nodes=[0, 4])], scene=0,
    )
    Path(__file__).with_name(name + '.gltf').write_text(json.dumps(asset, indent=2) + '\n', newline='\n')


model('antenna', False, '2d_uastc.ktx2')
model('ears', True, '2d_etc1s.ktx2')
