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
        if len(idx) >= 3: self.faces.append((tuple(idx), mat))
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
            for i in range(seg): self.quad(rows[j][i],rows[j][(i+1)%seg],rows[j+1][(i+1)%seg],rows[j+1][i],mat)
    def write(self, name, materials):
        lines=[f'# Original CarRust procedural mesh: {self.name}', f'mtllib {name}.mtl', 's 1']
        for p in self.v: lines.append('v %.6f %.6f %.6f'%p)
        active=None; uv_index=0
        for ids,mat in self.faces:
            if mat!=active: lines.extend((f'o {mat}',f'usemtl {mat}')); active=mat
            points=[self.v[i-1] for i in ids]
            normal=cross(tuple(points[1][j]-points[0][j] for j in range(3)),tuple(points[2][j]-points[0][j] for j in range(3)))
            axis=max(range(3),key=lambda j:abs(normal[j]))
            axes={0:(1,2),1:(0,2),2:(0,1)}[axis]
            uv=[]
            for point in points:
                lines.append('vt %.6f %.6f'%(point[axes[0]]/1.6,point[axes[1]]/1.6)); uv_index+=1; uv.append(uv_index)
            lines.append('f '+' '.join(f'{vertex}/{tex}' for vertex,tex in zip(ids,uv)))
        (OUT/f'{name}.obj').write_text('\n'.join(lines)+'\n')
        mtl=[]
        for key,color in materials.items():
            alpha=0.58 if key=='glass' else 1.0
            mtl.append(f'newmtl {key}\nKd {color[0]:.4f} {color[1]:.4f} {color[2]:.4f}\nd {alpha:.3f}\nKa 0.025 0.025 0.025\nKs 0.42 0.42 0.42\nNs 72\nmap_Kd ../../textures/vehicle/{key}.png')
        (OUT/f'{name}.mtl').write_text('\n\n'.join(mtl)+'\n')

def add(a,b): return tuple(x+y for x,y in zip(a,b))
def mul(v,s): return tuple(x*s for x in v)
def cross(a,b): return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def unit(v):
    l=math.sqrt(sum(x*x for x in v)); return tuple(x/l for x in v)

def body_mesh():
    m=Mesh('Elegy RH8 coupe body and cockpit')
    # Longitudinal stations; each cross-section is a rounded shoulder/belt/roof profile.
    # Side-glazing aperture is intentionally open: glass is inset as its own thin surfaces.
    stations=[(-2.35,.48,.53,.57),(-2.15,.76,.62,.64),(-1.72,.91,.72,.72),(-1.12,.92,.79,1.02),(-.72,.88,.78,1.30),(-.30,.83,.76,1.42),(.38,.84,.75,1.40),(.83,.91,.78,1.12),(1.35,.94,.77,.87),(1.90,.82,.69,.76),(2.25,.61,.60,.72),(2.38,.30,.52,.68)]
    # ring points (z half-width, height): underbody -> sill -> shoulder -> roof edge -> crown -> opposite side
    ring_count=12; rows=[]
    for x,w,shoulder,roof in stations:
        profile=[(0,.40),(w*.82,.40),(w,.56),(w*.98,shoulder),(w*.78,shoulder+.10),(w*.54,roof-.12),(w*.36,roof),(0,roof+.015),(-w*.36,roof),(-w*.54,roof-.12),(-w*.78,shoulder+.10),(-w*.98,shoulder),(-w,.56),(-w*.82,.40)]
        row=[m.vertex((x,y,z)) for z,y in profile]; rows.append(row)
    for a,b in zip(rows,rows[1:]):
        for i in range(len(a)-1):
            # front clip / hood / rear deck and side panels by longitudinal zone
            x=(stations[rows.index(a)][0]+stations[rows.index(b)][0])/2
            mat='paint'
            # Side-window openings between the shoulder and roof are cut out of the shell;
            # inset translucent panels are added slightly inward to avoid coplanar overlap.
            side_window = (-0.80<x<0.92 and i in (4,9))
            if side_window:
                inward=0.025 if i==4 else -0.025
                ids=[]
                for vi in (a[i],a[i+1],b[i+1],b[i]):
                    vx,vy,vz=m.v[vi-1]; ids.append(m.vertex((vx,vy,vz-inward)))
                m.quad(*ids,'glass')
                continue
            # Clip the lower side shell to circular tire envelopes; the separate arch
            # flare follows the same radius, leaving visible tire/wheel-well clearance.
            cxw=-1.48 if x<0 else 1.42
            center_y=0.46
            side_panel=i in (2,3,10,11)
            if side_panel and abs(x-cxw)<0.56 and 0.40 < sum(m.v[k-1][1] for k in (a[i],a[i+1],b[i+1],b[i]))/4 < 0.98:
                cy=sum(m.v[k-1][1] for k in (a[i],a[i+1],b[i+1],b[i]))/4
                if (x-cxw)**2+(cy-center_y)**2 < 0.53**2:
                    continue
            # Sloping cowl and rear hatch glazing is part of the surface, not painted body.
            if (0.38<x<0.83 and i in (5,6)) or (-1.12<x<-0.72 and i in (5,6)):
                mat='glass'
            m.quad(a[i],a[i+1],b[i+1],b[i],mat)
    m.face(tuple(rows[0]),'paint'); m.face(tuple(reversed(rows[-1])),'paint')
    # Sculpted hood twin creases, front grille cavity, lower splitter, rear diffuser.
    for z in (-.42,.42):
        m.cylinder((1.52,.795,z),(1,0,0),.018,.92,'trim',12)
    grille=[m.vertex((2.385,.43,-.34)),m.vertex((2.385,.68,-.25)),m.vertex((2.385,.68,.25)),m.vertex((2.385,.43,.34))]
    m.face(grille,'grille')
    for yy in (.47,.52,.57,.62): m.cylinder((2.39,yy,0),(0,0,1),.008,.56,'trim',8)
    m.cylinder((2.40,.44,0),(1,0,0),.025,1.48,'trim',24)
    # Angular headlight housings and red rear twin round lamps, mirrored sides
    for side in (-1,1):
        m.sphere((2.24,.72,side*.55),(.12,.075,.24),'lamp_white',8,16)
        m.sphere((-2.25,.69,side*.38),(.07,.13,.12),'lamp_red',8,16)
        m.sphere((-2.25,.69,side*.60),(.07,.13,.12),'lamp_red',8,16)
        # flared arches: toroidal arch segments along a half-circle; wheel wells remain open
        for cx in (-1.48,1.42):
            pts=[]
            for j in range(17):
                a=math.pi*j/16
                pts.append((cx+.51*math.cos(a),.54+.50*math.sin(a),side*(.91+.02*math.sin(a))))
            for p,q in zip(pts,pts[1:]): m.cylinder(mul(add(p,q),.5),unit(tuple(qi-pi for qi,pi in zip(q,p))),.048,math.dist(p,q)*1.02,'paint',8)
        # GT rear wing uprights + aerofoil
        for x in (-2.0,-1.68): m.cylinder((x,1.00,side*.52),(0,1,0),.035,.40,'trim',10)
    m.cylinder((-1.84,1.22,0),(0,0,1),.055,1.72,'paint',16)
    # Four exhaust tips + diffuser fins
    for z in (-.53,-.35,.35,.53): m.cylinder((-2.36,.43,z),(-1,0,0),.065,.14,'metal',20,.043)
    for z in (-.38,-.13,.13,.38): m.cylinder((-2.19,.40,z),(0,1,0),.018,.26,'trim',8)
    # Interior visible from open side glazing: floor, dashboard, center console, two sport seats.
    m.cylinder((-.10,.58,0),(1,0,0),.04,1.42,'interior',20)
    m.cylinder((.52,.91,0),(0,0,1),.045,1.40,'interior',16)
    # seats: backrest and base as rounded low-poly cushions
    for z in (-.39,.39):
        m.sphere((-.67,.80,z),(.20,.30,.18),'seat',10,16)
        m.sphere((-.91,.58,z),(.32,.10,.19),'seat',8,16)
        m.cylinder((-.71,.79,z+(.13 if z>0 else -.13)),(0,1,0),.018,.22,'metal',8)
    # steering wheel oriented across cabin width; rim segmented cylinder torus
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
'paint':(.72,.035,.025),'glass':(.055,.13,.18),'grille':(.015,.02,.025),'trim':(.035,.04,.045),'lamp_white':(.86,.91,.95),'lamp_red':(.75,.012,.018),'metal':(.38,.40,.42),'interior':(.075,.07,.065),'seat':(.12,.025,.02),'rubber':(.025,.027,.03),'rim':(.57,.60,.62),'brake':(.22,.23,.24),'caliper':(.82,.025,.02),'leather':(.11,.07,.04),'hub':(.5,.05,.03)}

def write_png(path, rgba):
    # 64px procedural material tiles with gentle deterministic variation.
    w=h=64; key=path.stem; base=rgba[:3]; alpha=rgba[3]
    rows=[]
    for y in range(h):
        row=bytearray([0])
        for x in range(w):
            band=((x//8)+(y//8))%2
            delta=5 if band else -3
            if key in ('rubber','grille','trim'): delta=10 if (x+y)%8<2 else -4
            elif key in ('rim','metal','hub','caliper'): delta=12 if x%16<2 or y%16<2 else -2
            elif key in ('lamp_white','lamp_red'): delta=18 if (x//8)%2==0 else -5
            elif key=='glass': delta=14 if (x+y)%19<2 else -3
            color=[max(0,min(255,c+delta)) for c in base]
            a=max(35,min(190,alpha+(22 if key=='glass' and (x+y)%19<2 else 0))) if key=='glass' else 255
            row.extend((*color,a))
        rows.append(bytes(row))
    raw=b''.join(rows)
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
