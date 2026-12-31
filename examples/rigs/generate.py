"""Original jointed cutouts, under the repository MIT licence. Run with Python 3.

Textures referenced in place from three.js r187 examples/textures/ktx2/
2d_etc1s.ktx2 and 2d_uastc.ktx2 (three.js authors, MIT, see the checkout's LICENSE).
"""
import base64
import json
from pathlib import Path
from struct import pack

BYTE, UNSIGNED_BYTE, FLOAT = 5120, 5121, 5126
SNORM = 127
SHOULDER = (30, 20)
ROOT, ARM = 0, 1


def model(name, ears, texture):
    vertices = []

    def panel(left, bottom, right, top, bone=ROOT):
        for u, v in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)]:
            vertices.append(((left, right)[u], (bottom, top)[v], u, 1 - v, bone))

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
    panel(30, 12, 78, 28, ARM)
    panel(78, 7, 96, 33, ARM)

    # Four-byte aligned attributes, including padding after BYTE VEC3.
    data = bytearray()
    for x, y, u, v, joint in vertices:
        data += pack('<4b4b2f4B4B', x, y, 0, 0, 0, 0, SNORM, 0,
                     u, v, joint, 0, 0, 0, 255, 0, 0, 0)
    stride = len(data) // len(vertices)
    views = [dict(buffer=0, byteLength=len(data), byteStride=stride)]
    accessors = []

    def field(offset, component, shape, **kwargs):
        accessors.append(dict(bufferView=0, byteOffset=offset, componentType=component,
                              type=shape, count=len(vertices), **kwargs))
        return len(accessors) - 1

    xs, ys, *_ = zip(*vertices)
    attributes = dict(
        POSITION=field(0, BYTE, 'VEC3', normalized=True,
                       min=[min(xs), min(ys), 0], max=[max(xs), max(ys), 0]),
        NORMAL=field(4, BYTE, 'VEC3', normalized=True),
        TEXCOORD_0=field(8, FLOAT, 'VEC2'),
        JOINTS_0=field(16, UNSIGNED_BYTE, 'VEC4'),
        WEIGHTS_0=field(20, UNSIGNED_BYTE, 'VEC4', normalized=True),
    )
    shoulder = [value / SNORM for value in SHOULDER] + [0]
    bind_start = len(data)
    for x, y, z in [[0, 0, 0], shoulder]:
        data += pack('<16f', 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1)
    views.append(dict(buffer=0, byteOffset=bind_start, byteLength=len(data) - bind_start))
    inverses = len(accessors)
    accessors.append(dict(bufferView=1, componentType=FLOAT, type='MAT4', count=2))
    required = ['KHR_mesh_quantization', 'KHR_texture_basisu']
    uri = 'data:application/octet-stream;base64,' + base64.b64encode(data).decode()
    asset = dict(
        asset=dict(version='2.0'), extensionsRequired=required,
        extensionsUsed=required + ['KHR_materials_emissive_strength'],
        buffers=[dict(byteLength=len(data), uri=uri)], bufferViews=views, accessors=accessors,
        images=[dict(uri=texture, mimeType='image/ktx2')],
        textures=[dict(extensions=dict(KHR_texture_basisu=dict(source=0)))],
        materials=[dict(doubleSided=True, emissiveFactor=[0.14, 0.025, 0.0],
                        extensions=dict(KHR_materials_emissive_strength=dict(emissiveStrength=2)),
                        pbrMetallicRoughness=dict(baseColorTexture=dict(index=0), metallicFactor=0))],
        meshes=[dict(primitives=[dict(attributes=attributes, material=0)])],
        skins=[dict(joints=[0, 1], skeleton=0, inverseBindMatrices=inverses)],
        nodes=[dict(name='Body', children=[1]), dict(name='Shoulder', translation=shoulder),
               dict(name=name, mesh=0, skin=0)],
        scenes=[dict(nodes=[0, 2])], scene=0,
    )
    Path(__file__).with_name(name + '.gltf').write_text(json.dumps(asset, indent=2) + '\n', newline='\n')


model('antenna', False, '2d_uastc.ktx2')
model('ears', True, '2d_etc1s.ktx2')
