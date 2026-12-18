#!/usr/bin/env python3
"""Structural validation for the generated OBJ/MTL/JSON/rig content (stdlib only)."""
import json, re
from pathlib import Path
root=Path(__file__).resolve().parents[1]
rig=json.loads((root/'data/carrust/rig/elegy_rig.json').read_text())
assert len(rig['parts'])==6 and len({p['name'] for p in rig['parts']})==6
assert rig['parts'][1]['offset']==[1.42,0.46,0.88]
for name in ('elegy_body','elegy_wheel','elegy_steering'):
    base=root/'assets/carrust/models/vehicle'/name
    wrapper=json.loads(base.with_suffix('.json').read_text())
    assert wrapper['loader']=='neoforge:obj'
    obj=base.with_suffix('.obj').read_text().splitlines()
    verts=[l for l in obj if l.startswith('v ')]; uvs=[l for l in obj if l.startswith('vt ')]; faces=[l for l in obj if l.startswith('f ')]
    assert verts and uvs and faces
    mats={l[7:] for l in obj if l.startswith('usemtl ')}
    declared={l[7:] for l in base.with_suffix('.mtl').read_text().splitlines() if l.startswith('newmtl ')}
    assert mats<=declared
    if name=='elegy_body':
        assert {'glass','lamp_white','lamp_red','seat','interior','grille'} <= mats
    if name=='elegy_wheel':
        assert {'rubber','rim','brake','caliper'} <= mats
    for f in faces:
        for token in f.split()[1:]:
            refs=token.split('/')
            ix=int(refs[0]); assert 1<=ix<=len(verts),(name,ix,len(verts))
            assert len(refs)>1 and 1<=int(refs[1])<=len(uvs),(name,token,len(uvs))
    mtl=base.with_suffix('.mtl').read_text()
    assert 'newmtl glass' in mtl and 'd 0.580' in mtl
    assert 'map_Kd ../../textures/vehicle/' in mtl
    for tex in wrapper['textures'].values():
        path=root/'assets/carrust/textures/vehicle'/(tex.split('/')[-1]+'.png')
        assert path.is_file(),tex
        assert path.stat().st_size>100, f'{tex}: unexpectedly flat/low-detail texture'
for p in root.rglob('*.json'): json.loads(p.read_text())
print('Assets OK: six rig parts; OBJ face indices/materials/textures and all JSON validated.')
