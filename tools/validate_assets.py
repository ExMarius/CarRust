#!/usr/bin/env python3
"""Structural validation for the generated OBJ/MTL/JSON/rig content (stdlib only)."""
import json
import struct
import zlib
from pathlib import Path
root=Path(__file__).resolve().parents[1]
rig=json.loads((root/'data/carrust/rig/elegy_rig.json').read_text())
assert len(rig['parts'])==6 and len({p['name'] for p in rig['parts']})==6
assert rig['parts'][1]['offset']==[1.42,0.46,0.88]
assert rig['driver_seat']==[-0.55,0.62,-0.39]
assert 0.4<=rig['wheel_radius']<=0.5 and rig['wheelbase']>2.5 and rig['track']>1.5
for name in ('elegy_body','elegy_wheel','elegy_steering'):
    base=root/'assets/carrust/models/vehicle'/name
    wrapper=json.loads(base.with_suffix('.json').read_text())
    assert wrapper['loader']=='neoforge:obj'
    obj=base.with_suffix('.obj').read_text().splitlines()
    verts=[tuple(map(float,l.split()[1:4])) for l in obj if l.startswith('v ')]
    faces=[l for l in obj if l.startswith('f ')]
    assert verts and faces
    mats={l[7:] for l in obj if l.startswith('usemtl ')}
    declared={l[7:] for l in base.with_suffix('.mtl').read_text().splitlines() if l.startswith('newmtl ')}
    assert mats<=declared
    assert mats<=set(wrapper['textures']), (name, mats-set(wrapper['textures']))
    for f in faces:
        refs=[int(token.split('/')[0]) for token in f.split()[1:]]
        assert len(refs)>=3
        for ix in refs: assert 1<=ix<=len(verts),(name,ix,len(verts))
        a,b,c=(verts[ix-1] for ix in refs[:3])
        ab=[b[i]-a[i] for i in range(3)]; ac=[c[i]-a[i] for i in range(3)]
        normal=(ab[1]*ac[2]-ab[2]*ac[1],ab[2]*ac[0]-ab[0]*ac[2],ab[0]*ac[1]-ab[1]*ac[0])
        assert sum(n*n for n in normal)>1e-12, f'{name}: degenerate face {f}'
    if name=='elegy_body':
        assert max(v[0] for v in verts)<2.6, 'body contains a stray longitudinal bar or spike'
        assert min(v[0] for v in verts)>-2.6
    for tex in wrapper['textures'].values():
        path=root/'assets/carrust/textures/vehicle'/(tex.split('/')[-1]+'.png')
        assert path.is_file(),tex
        data=path.read_bytes()
        assert data[:8]==b'\x89PNG\r\n\x1a\n', tex
        width,height=struct.unpack('>II',data[16:24])
        assert width==height==16, (tex,width,height)
        cursor=8; chunks=[]
        while cursor<len(data):
            size=struct.unpack('>I',data[cursor:cursor+4])[0]
            kind=data[cursor+4:cursor+8]; payload=data[cursor+8:cursor+8+size]
            crc=struct.unpack('>I',data[cursor+8+size:cursor+12+size])[0]
            assert crc==(zlib.crc32(kind+payload)&0xffffffff), tex
            if kind==b'IDAT': chunks.append(payload)
            cursor+=12+size
            if kind==b'IEND': break
        decoded=zlib.decompress(b''.join(chunks))
        assert len(decoded)==height*(1+4*width), tex
for p in root.rglob('*.json'): json.loads(p.read_text())
items=json.loads((root/'data/carrust/horizon/creative_tab/carrust.json').read_text())
assert 'carrust:elegy_rh8' in items['items']
for item in ('elegy_rh8','elegy_body','elegy_wheel','elegy_steering'):
    definition=json.loads((root/f'data/carrust/horizon/item/{item}.json').read_text())
    model=json.loads((root/f'assets/carrust/models/item/{item}.json').read_text())
    assert definition['template']=='minecraft:iron_ingot'
    assert model['loader']=='neoforge:obj'
    assert model['model'].startswith('carrust:models/vehicle/')
print('Assets OK: rig, native item/tab resources, OBJ faces/materials, PNG checksums and JSON validated.')
