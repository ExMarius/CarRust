#!/usr/bin/env python3
"""Generate CarRust's original, procedural Elegy-RH8-inspired vehicle meshes.

Coordinates: +X forward, +Y up, +Z left; vehicle origin at ground-plane center.
OBJ files are authoring/render assets, not proof Horizon's OBJ loader can render
item_display entities. The design is original and uses no Rockstar game assets.
"""
from __future__ import annotations
import json, math, struct, zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'assets/carrust/models/vehicle'
RIG_PATH = ROOT / 'data/carrust/rig/elegy_rig.json'

class Mesh:
    def __init__(self, name: str):
        self.name, self.v, self.faces = name, [], []
    def vertex(self, p):
        self.v.append(tuple(float(c) for c in p)); return len(self.v)
    def face(self, idx, mat):
        if len(idx) < 3: return
        a,b,c=(self.v[index-1] for index in idx[:3])
        ab=tuple(b[i]-a[i] for i in range(3)); ac=tuple(c[i]-a[i] for i in range(3))
        normal=cross(ab,ac)
        if sum(component*component for component in normal) < 1e-12: return
        self.faces.append((tuple(idx), mat))
    def quad(self, a,b,c,d,mat): self.face((a,b,c,d),mat)
    def cylinder(self, center, axis, radius, length, mat, n=24, inner=0.0):
        ax=unit(axis); u=unit(cross(ax,(0,1,0)) if abs(ax[1])<.9 else cross(ax,(1,0,0))); w=cross(ax,u)
        rings=[]
        for r,dist in ((radius,-length/2),(radius,length/2)):
            ring=[]
            for i in range(n):
                a=2*math.pi*i/n
                ring.append(self.vertex(add(center,add(mul(ax,dist),add(mul(u,r*math.cos(a)),mul(w,r*math.sin(a)))))))
            rings.append(ring)
        for i in range(n): self.quad(rings[0][i],rings[0][(i+1)%n],rings[1][(i+1)%n],rings[1][i],mat)
        self.face(tuple(reversed(rings[0])),mat); self.face(tuple(rings[1]),mat)
    def sphere(self, center, scale, mat, rings=8, seg=16):
        rows=[]
        for j in range(rings+1):
            phi=-math.pi/2+math.pi*j/rings
            row=[]
            for i in range(seg):
                th=2*math.pi*i/seg
                row.append(self.vertex((center[0]+scale[0]*math.cos(phi)*math.cos(th),center[1]+scale[1]*math.sin(phi),center[2]+scale[2]*math.cos(phi)*math.sin(th))))
            rows.append(row)
        for j in range(rings):
            for i in range(seg): self.quad(rows[j][i],rows[j+1][i],rows[j+1][(i+1)%seg],rows[j][(i+1)%seg],mat)
    def write(self, name, materials):
        lines=[f'# Original CarRust procedural mesh: {self.name}', f'mtllib {name}.mtl', 's 1']
        for p in self.v: lines.append('v %.6f %.6f %.6f'%p)
        active=None
        for ids,mat in self.faces:
            if mat!=active: lines.extend((f'o {mat}',f'usemtl {mat}')); active=mat
            lines.append('f '+' '.join(map(str,ids)))
        (OUT/f'{name}.obj').write_text('\n'.join(lines)+'\n')
        (OUT/f'{name}.mtl').write_text('\n'.join(f'newmtl {k}\nKd {v[0]:.4f} {v[1]:.4f} {v[2]:.4f}\nKa 0.04 0.04 0.04\nKs 0.3 0.3 0.3\nNs 48' for k,v in materials.items())+'\n')

def add(a,b): return tuple(x+y for x,y in zip(a,b))
def mul(v,s): return tuple(x*s for x in v)
def cross(a,b): return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def unit(v):
    l=math.sqrt(sum(x*x for x in v)); return tuple(x/l for x in v)

def box_mesh(m, bounds, mat):
    x0,x1,y0,y1,z0,z1=bounds
    v=[m.vertex(p) for p in ((x0,y0,z0),(x1,y0,z0),(x1,y0,z1),(x0,y0,z1),
                              (x0,y1,z0),(x1,y1,z0),(x1,y1,z1),(x0,y1,z1))]
    # Consistent outward winding is essential: item/OBJ renderers commonly cull backfaces.
    for face in ((v[0],v[1],v[2],v[3]),(v[4],v[7],v[6],v[5]),
                 (v[0],v[4],v[5],v[1]),(v[1],v[5],v[6],v[2]),
                 (v[2],v[6],v[7],v[3]),(v[3],v[7],v[4],v[0])):
        m.face(face,mat)

def panel(m, points, mat, reverse=False):
    points=tuple(reversed(points)) if reverse else points
    m.face(tuple(m.vertex(p) for p in points),mat)

def beam(m, a, b, radius, mat, sides=8):
    delta=tuple(b[i]-a[i] for i in range(3))
    m.cylinder(mul(add(a,b),.5),unit(delta),radius,math.dist(a,b),mat,sides)

def body_mesh():
    """Block-built original coupe/sedan shell with explicit apertures and tire relief."""
    m=Mesh('CarRust angular street coupe body, glazing and cabin')
    # Lower monocoque and sculpted front/rear body volumes.
    box_mesh(m,(-2.18,2.10,.43,.78,-.78,.78),'paint')
    box_mesh(m,(.96,2.31,.70,.98,-.81,.81),'paint')       # hood/front clip
    box_mesh(m,(-2.30,-1.39,.70,.97,-.80,.80),'paint')    # trunk/rear deck
    box_mesh(m,(2.20,2.40,.43,.72,-.82,.82),'paint')      # front bumper
    box_mesh(m,(-2.39,-2.19,.43,.72,-.82,.82),'paint')    # rear bumper
    # Hood inset, splitter, trunk lip, and restrained panel seams.
    box_mesh(m,(1.12,2.05,.985,1.005,-.59,.59),'paint')
    box_mesh(m,(2.405,2.43,.39,.45,-.69,.69),'trim')
    box_mesh(m,(-2.43,-2.39,.38,.43,-.72,.72),'trim')
    box_mesh(m,(-2.23,-2.17,1.01,1.07,-.72,.72),'paint')  # low spoiler lip
    for z in (-.47,.47): beam(m,(1.18,1.008,z),(1.93,1.008,z),.009,'trim',6)

    # Cabin roof and windscreen panels. Main glazing faces are deliberately inset between pillars.
    box_mesh(m,(-1.03,.57,1.62,1.78,-.67,.67),'paint')
    panel(m,((.54,1.62,-.62),(1.05,1.08,-.62),(1.05,1.08,.62),(.54,1.62,.62)),'glass',reverse=True)
    panel(m,((-1.03,1.62,.62),(-1.47,1.06,.62),(-1.47,1.06,-.62),(-1.03,1.62,-.62)),'glass',reverse=True)
    # Side window apertures on both flanks: forward door glass and rear quarter glass.
    for side in (-1,1):
        z=side*.735
        panel(m,((-.34,1.57,z),(.44,1.57,z),(.88,1.08,z),(-.34,1.08,z)),'glass',reverse=side>0)
        panel(m,((-1.00,1.57,z),(-.43,1.57,z),(-.43,1.08,z),(-1.42,1.08,z)),'glass',reverse=side>0)
        # Thick A/B/C pillars, sill and beltline trim frame the apertures.
        beam(m,(.48,1.63,side*.68),(.88,1.04,side*.77),.045,'paint',8)
        beam(m,(-.39,1.63,side*.68),(-.36,1.04,side*.77),.040,'paint',8)
        beam(m,(-1.05,1.63,side*.68),(-1.43,1.04,side*.77),.045,'paint',8)
        beam(m,(-1.05,1.63,side*.68),(.48,1.63,side*.68),.035,'paint',8)
        beam(m,(-1.43,1.04,side*.78),(.88,1.04,side*.78),.025,'trim',8)
        # Blocky side body panels, subdivided to leave stair-stepped wheel wells.
        xs=[-2.18+i*.14 for i in range(32)]
        ys=(.44,.56,.70,.84,.98,1.06)
        for xa,xb in zip(xs,xs[1:]):
            if xb>2.30: continue
            for ya,yb in zip(ys,ys[1:]):
                xm=(xa+xb)*.5; ym=(ya+yb)*.5
                if any((xm-cx)**2+(ym-.46)**2 < .535**2 for cx in (-1.48,1.42)):
                    continue
                panel(m,((xa,ya,side*.83),(xb,ya,side*.83),(xb,yb,side*.83),(xa,yb,side*.83)),'paint',reverse=side<0)
        # Wheel-arch lips: separate low-poly flares around each tire opening.
        for cx in (-1.48,1.42):
            points=[]
            for j in range(17):
                angle=math.pi*j/16
                points.append((cx+.535*math.cos(angle),.46+.535*math.sin(angle),side*.865))
            for p,q in zip(points,points[1:]): beam(m,p,q,.042,'trim',8)
        # Door cut lines, recessed handles, mirror and sill trim.
        beam(m,(-.28,.50,side*.842),(-.28,.96,side*.842),.008,'trim',6)
        beam(m,(1.04,.50,side*.842),(1.04,.96,side*.842),.008,'trim',6)
        box_mesh(m,(-.12,.10,.88,.91,side*.85,side*.88) if side>0 else (-.12,.10,.88,.91,-.88,-.85),'metal')
        box_mesh(m,(-.21,-.02,.89,.93,side*.87,side*.90) if side>0 else (-.21,-.02,.89,.93,-.90,-.87),'trim')
        beam(m,(-1.96,.47,side*.87),(1.95,.47,side*.87),.025,'trim',8)
        # Small mirrors on short stalks.
        beam(m,(.61,1.02,side*.79),(.69,1.17,side*1.02),.025,'metal',8)
        box_mesh(m,(.60,.82,1.12,1.25,side*1.12,side*1.02) if side>0 else (.60,.82,1.12,1.25,-1.12,-1.02),'paint')

    # Front fascia: twin abstract grille openings, plate, lower intake and clear lamps.
    for side in (-1,1):
        box_mesh(m,(2.405,2.435,.68,.88,side*.70,side*.40),'lamp_white')
        box_mesh(m,(2.41,2.44,.47,.57,side*.23,side*.05),'grille')
        box_mesh(m,(-2.435,-2.405,.69,.89,side*.72,side*.48),'lamp_red')
        box_mesh(m,(-2.44,-2.41,.53,.80,side*.43,side*.25),'lamp_red')
        box_mesh(m,(2.437,2.448,.62,.66,side*.70,side*.40),'trim')
    box_mesh(m,(2.41,2.445,.61,.80,-.31,.31),'grille')
    box_mesh(m,(2.445,2.46,.49,.54,-.24,.24),'metal')
    box_mesh(m,(2.462,2.47,.50,.53,-.20,.20),'trim')
    # Rear plate recess and diffuser/exhausts.
    box_mesh(m,(-2.445,-2.455,.49,.67,-.30,.30),'trim')
    box_mesh(m,(-2.46,-2.47,.52,.63,-.23,.23),'metal')
    for z in (-.57,.57): m.cylinder((-2.40,.44,z),(-1,0,0),.055,.12,'metal',16,.035)
    for z in (-.34,-.12,.12,.34): box_mesh(m,(-2.19,-2.14,.43,.62,z-.018,z+.018),'trim')

    # Interior: dark dashboard, central console, two seats, steering column and wheel.
    box_mesh(m,(.43,.92,.94,1.12,-.58,.58),'interior')
    box_mesh(m,(.32,.62,.75,1.02,-.13,.13),'trim')
    for z in (-.37,.37):
        box_mesh(m,(-.93,-.47,.76,.91,z-.20,z+.20),'seat')
        box_mesh(m,(-.73,-.49,.90,1.39,z-.19,z+.19),'seat')
        box_mesh(m,(-.75,-.69,1.02,1.08,z-.17,z+.17),'trim')
    add_steering(m,(.63,.95,-.39))
    return m

def add_steering(m,c):
    # wheel plane approximately vertical; torus around X axis
    n=24; outer=[]; inner=[]
    for i in range(n):
        a=2*math.pi*i/n
        outer.append(m.vertex((c[0],c[1]+.16*math.cos(a),c[2]+.16*math.sin(a))))
        inner.append(m.vertex((c[0],c[1]+.125*math.cos(a),c[2]+.125*math.sin(a))))
    for i in range(n): m.quad(outer[i],outer[(i+1)%n],inner[(i+1)%n],inner[i],'metal')
    hub=m.vertex(c)
    for i in (0,8,16): m.cylinder(c,(0,math.cos(i*math.pi/12),math.sin(i*math.pi/12)),.012,.26,'metal',8)

def wheel_mesh():
    m=Mesh('Sport wheel assembly, pivot at axle center')
    # local axis is +Z; rotation axis through (0,0,0)
    n=48; rings=[(.37,-.16),(.43,-.13),(.46,-.08),(.46,.08),(.43,.13),(.37,.16),(.31,.16),(.31,-.16)]
    loops=[]
    for r,z in rings:
        loops.append([m.vertex((r*math.cos(2*math.pi*i/n),r*math.sin(2*math.pi*i/n),z)) for i in range(n)])
    for j in range(len(loops)):
        a,b=loops[j],loops[(j+1)%len(loops)]
        for i in range(n): m.quad(a[i],a[(i+1)%n],b[(i+1)%n],b[i],'rubber' if j<5 else 'rim')
    # raised tread bars, directional blocks
    for k in range(32):
        a=2*math.pi*k/32
        m.cylinder((.452*math.cos(a),.452*math.sin(a),0),(-math.sin(a),math.cos(a),.18),.012,.20,'rubber',6)
    # rim barrel and hub plus 10 paired spokes on both faces
    for sign in (-1,1):
        z=sign*.17
        m.cylinder((0,0,z),(0,0,1),.305,.035,'rim',48)
        m.cylinder((0,0,z+sign*.025),(0,0,1),.12,.05,'metal',32)
        m.cylinder((0,0,z+sign*.055),(0,0,1),.045,.018,'trim',24)
        m.cylinder((0,0,z-sign*.018),(0,0,1),.255,.012,'brake',40)
        for i in range(10):
            a=2*math.pi*i/10
            p=(.10*math.cos(a),.10*math.sin(a),z+sign*.025)
            q=(.29*math.cos(a+.15),.29*math.sin(a+.15),z+sign*.025)
            m.cylinder(mul(add(p,q),.5),unit(tuple(v-u for u,v in zip(p,q))),.014,.22,'rim',8)
        # lug bolts
        for i in range(5):
            a=2*math.pi*i/5
            m.sphere((.079*math.cos(a),.079*math.sin(a),z+sign*.04),(.012,.012,.009),'metal',5,8)
    # caliper at 10 o'clock
    m.sphere((-.20,.17,0),(.065,.11,.045),'caliper',8,10)
    return m

def steering_mesh():
    m=Mesh('Three-spoke steering wheel, pivot at column center')
    # local steering-column axis is +X; pivot at origin
    c=(0,0,0); n=32; outer=[]; inner=[]
    for i in range(n):
        a=2*math.pi*i/n
        outer.append(m.vertex((0,.19*math.cos(a),.19*math.sin(a))))
        inner.append(m.vertex((0,.16*math.cos(a),.16*math.sin(a))))
    for i in range(n): m.quad(outer[i],outer[(i+1)%n],inner[(i+1)%n],inner[i],'leather')
    m.cylinder((0,0,0),(1,0,0),.055,.07,'hub',20)
    for a in (math.pi/2, math.pi*7/6, math.pi*11/6):
        end=(0,.165*math.cos(a),.165*math.sin(a))
        m.cylinder(mul(end,.5),(0,end[1],end[2]),.014,.34,'metal',8)
    return m

MATS={
'paint':(.72,.035,.025),'glass':(.055,.13,.18),'grille':(.015,.02,.025),'trim':(.035,.04,.045),'lamp_white':(.86,.91,.95),'lamp_red':(.75,.012,.018),'metal':(.38,.40,.42),'interior':(.16,.13,.095),'seat':(.58,.40,.22),'rubber':(.025,.027,.03),'rim':(.57,.60,.62),'brake':(.22,.23,.24),'caliper':(.82,.025,.02),'leather':(.11,.07,.04),'hub':(.5,.05,.03)}

def write_png(path, rgba):
    # Tiny valid 16x16 RGBA palette atlas, stdlib-only.
    w=h=16; raw=b''.join(b'\0'+bytes(rgba)*w for _ in range(h))
    def chunk(kind,data): return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data)&0xffffffff)
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',w,h,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(raw,9))+chunk(b'IEND',b''))

def main():
    OUT.mkdir(parents=True,exist_ok=True); RIG_PATH.parent.mkdir(parents=True,exist_ok=True)
    body_mesh().write('elegy_body',MATS); wheel_mesh().write('elegy_wheel',MATS); steering_mesh().write('elegy_steering',MATS)
    for key,rgb in MATS.items():
        alpha=150 if key=='glass' else 255
        write_png(ROOT/f'assets/carrust/textures/vehicle/{key}.png',(*[round(c*255) for c in rgb],alpha))
    rig={"schema":1,"units":"meters","axes":{"forward":"+X","up":"+Y","left":"+Z"},"vehicle_origin":[0,0,0],"driver_seat":[-0.55,0.62,-0.39],"wheel_radius":0.46,"wheelbase":2.90,"track":1.76,"parts":[
      {"name":"body","mesh":"elegy_body","offset":[0,0,0]},
      {"name":"wheel_fl","mesh":"elegy_wheel","offset":[1.42,0.46,0.88],"steer":True},
      {"name":"wheel_fr","mesh":"elegy_wheel","offset":[1.42,0.46,-0.88],"steer":True},
      {"name":"wheel_rl","mesh":"elegy_wheel","offset":[-1.48,0.46,0.88],"steer":False},
      {"name":"wheel_rr","mesh":"elegy_wheel","offset":[-1.48,0.46,-0.88],"steer":False},
      {"name":"steering","mesh":"elegy_steering","offset":[0.63,0.95,-0.39],"steer":True}]}
    RIG_PATH.write_text(json.dumps(rig,indent=2)+'\n')
    for name in ('elegy_body','elegy_wheel','elegy_steering'):
        obj=(OUT/f'{name}.obj').read_text(); assert 'usemtl ' in obj and '\nf ' in obj
        for line in obj.splitlines():
            if line.startswith('f '):
                assert all(0<int(x.split('/')[0])<=obj.count('\nv ') for x in line.split()[1:]), (name,line)
        wrapper={"loader":"neoforge:obj","model":f"carrust:models/vehicle/{name}.obj","shade_quads":True,"textures":{k:f"carrust:vehicle/{k}" for k in MATS}}
        (OUT/f'{name}.json').write_text(json.dumps(wrapper,indent=2)+'\n')
    item_models=ROOT/'assets/carrust/models/item'; item_models.mkdir(parents=True,exist_ok=True)
    for part in ('body','wheel','steering'):
        (item_models/f'elegy_{part}.json').write_bytes((OUT/f'elegy_{part}.json').read_bytes())
    print('Generated Elegy procedural meshes and rig:',[(p.name,p.stat().st_size) for p in sorted(OUT.iterdir())])
if __name__=='__main__': main()
