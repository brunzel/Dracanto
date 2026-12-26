"""Export Canti, the animated dragon, from his Blender scene:

    blender --background art/dragon/dragon.blend --python tools/export-dragon.py

Writes the deterministic, bounded assets/models/plush_dragon/dragon.glb and
clips.json, and saves the sampled poses as keys in art/dragon/dragon.blend.
Paths are relative to the repository. Any other scene is refused.
"""
import bmesh
import bpy
import json
import math
import struct
import sys
from pathlib import Path
from mathutils import Matrix, Vector, Quaternion

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / 'assets/models/plush_dragon'
OUT.mkdir(parents=True, exist_ok=True)
scene = bpy.context.scene
if scene.name != 'Canti':
    sys.exit('Open art/dragon/dragon.blend: this script exports only that scene.')
objects = {o.name:o for o in scene.objects if o.type == 'EMPTY'}
parts = {o.parent.name:o for o in scene.objects if o.type == 'MESH' and o.parent}
parents = {n:o.parent.name for n,o in objects.items() if o.parent}

def marker(m):
    """Vertex alpha. Materials named "Glow ..." get 2: the shader draws them
    unlit, tinted by the glow of the active theme. Eyes and costumes get 0.5, so the
    theme rim light never tints pupils or accessories (a dark top hat would
    otherwise take on the glow hue)."""
    if m.name.startswith('Glow'):
        return 2.0
    return 0.5 if m.name in ('Button eyes', 'Eye gloss') or m.name.startswith('Costume') else 1.0
colors = [tuple(m.diffuse_color)[:3] + (marker(m),) for m in parts['body'].data.materials]
# Fabric colors blend softly across their seams (see `soft_colors`).
SOFT = {i for i, m in enumerate(parts['body'].data.materials)
        if m.name in ('Ember fabric', 'Cream fabric', 'Blush')}

def orient_outward(mesh):
    """Turn inside-out closed shells outward and return how many were turned.
    Shells built in a mirrored frame (the +Z eye, cheek and the cylinders) have
    inward normals, which the shader lights from the wrong side."""
    bm=bmesh.new(); bm.from_mesh(mesh)
    seen=set(); turned=0
    for seed in bm.faces:
        if seed in seen: continue
        seen.add(seed); shell=[seed]
        for face in shell:  # grows while walking the connected faces
            for other in (f for e in face.edges for f in e.link_faces):
                if other not in seen: seen.add(other); shell.append(other)
        if any(len(e.link_faces)!=2 for f in shell for e in f.edges): continue
        origin=seed.verts[0].co
        volume=0.
        for face in shell:
            ring=[v.co-origin for v in face.verts]
            volume+=sum(ring[0].dot(a.cross(b)) for a,b in zip(ring[1:],ring[2:]))
        if volume<0:
            for face in shell: face.normal_flip()
            turned+=1
    if turned:
        bm.normal_update(); bm.to_mesh(mesh); mesh.update()
    bm.free()
    return turned
turned={name:n for name,o in parts.items() if (n:=orient_outward(o.data))}

# Lower face is a padded jaw, with the red mouth lining carried by it.
# All clip times are seconds. A full loop includes its identical end pose.
durations={'idle':2.4,'walk':1.2,'fly':1.4,'fire':2.8,
           'bob':1.,'count':3.,'jump':2.,'bow':3.,'nod':2.,'peek':4.,
           'stumble':3.,'sneeze':2.8,'chase':4.,'sleep':4.,'wake':2.,
           'guitar':2.4,'lap':4.,'sad':5.}
base={n:tuple(o['export_base']) for n,o in objects.items()}
for o in objects.values():
    o.animation_data_clear()
scene.timeline_markers.clear()
# Canti stands upright: `front_*` are arms, `back_*` legs. A clip only
# states what the figure does (`rig`); `figure` turns that into node transforms.
# Signs: he faces -X, so positive leans and nods go forward and down, a negative
# leg angle swings the foot forward, and positive tail lift raises the tip.
REST = dict(x=0., y=0., z=0., air=0., lean=0., roll=0., turn=0.,  # hips, height off the floor
            nod=0., tilt=0., look=0., jaw=0.,
            arm_left=(1.38,-.02), arm_right=(.42,.98),  # raise from straight down, outward angle
            wing=.0, sweep=0., legs=(0.,0.), lifts=(0.,0.), tail=0., tail_lift=0.)
AIM = (1.62,-.18)  # the microphone right at the mouth
# How the arms are modeled; the scene stores it if it differs from the default.
ARM_REST = tuple(scene.get('arm_rest',(.42,.98)))


def smooth(u):
    u=max(0,min(1,u))
    return u*u*(3-2*u)

def pulse(t,start,end):
    return math.sin(math.pi*max(0,min(1,(t-start)/(end-start))))**2

def hold(t,start,full,fade,end):
    """0 -> 1 between start and full, back to 0 between fade and end."""
    return smooth((t-start)/(full-start))*(1-smooth((t-fade)/(end-fade)))

def mix(a,b,u):
    return tuple(x+(y-x)*u for x,y in zip(a,b))

def arm_turn(raise_,out,side):
    axis=Vector((-side*math.sin(out),0,-math.cos(out)))
    return Quaternion(axis,raise_)

def rig(clip,t):
    r=dict(REST); p=2*math.pi*t/durations[clip]
    left,right=REST['arm_left'],REST['arm_right']
    if clip=='idle':
        r.update(y=.012*(1-math.cos(p)), roll=.025*math.sin(p), tilt=-.05*math.sin(p),
                 arm_right=(.42+.05*math.sin(p),.98), wing=.06*math.sin(p), tail=.16*math.sin(p-.7))
    elif clip=='walk':
        # A plush waddle: the hips roll over the planted foot.
        r.update(y=.03*(1-math.cos(2*p)), roll=.10*math.sin(p), tilt=-.09*math.sin(p), lean=.05,
                 arm_right=(.55+.35*math.sin(p),.55), arm_left=(1.30+.08*math.sin(p),.0),
                 legs=(-.36*math.sin(p),.36*math.sin(p)),
                 lifts=(.16*max(0,math.cos(p)),.16*max(0,-math.cos(p))), tail=.24*math.sin(p-.5))
    elif clip in ('fly','lap'):
        lap=clip=='lap'
        r.update(air=1.+.10*math.sin(p), lean=.95 if not lap else .70+.08*math.sin(p),
                 roll=.16*math.sin(p) if lap else 0., nod=-.62 if not lap else -.42,
                 arm_left=(2.45,.15), arm_right=(2.45,.15) if not lap else (2.2+.2*math.sin(2*p),.8),
                 wing=.45*math.sin(4*p if lap else 2*p), sweep=-.90 if not lap else -.65, legs=(.95+.10*math.sin(p),.95-.10*math.sin(p)),
                 jaw=.34 if lap else .10, tail=.15*math.sin(p), tail_lift=-.45)
    elif clip=='fire':
        breath=pulse(t,.05,.75); blow=hold(t,.40,.70,2.05,2.55)
        r.update(lean=-.16*breath+.16*blow, nod=-.18*breath-.10*blow, jaw=.52*hold(t,.35,.6,2.05,2.35),
                 arm_left=mix(left,(.55,1.25),max(breath,blow)), arm_right=mix(right,(.80,1.25),max(breath,blow)),
                 wing=.30*max(breath,blow), tail_lift=.18*blow, tail=.12*math.sin(p-.7))
    elif clip=='bob':
        # Sings into the microphone, one bounce and one wide note per beat.
        beat=(1-math.cos(2*p))/2
        r.update(y=-.075*beat, roll=.075*math.sin(p), nod=-.10-.06*beat, tilt=-.12*math.sin(p),
                 jaw=.16+.44*beat, arm_left=AIM, arm_right=(1.75+.28*math.sin(2*p),.95),
                 wing=.16*math.sin(2*p), tail=.32*math.sin(p))
    elif clip=='count':
        # Conducts the three beats, then throws the paw up for the entry.
        tap=math.sin(math.pi*(t%1))**2 if t<2.85 else 0; go=smooth((t-2.65)/.35)
        r.update(y=-.05*tap, nod=.12*tap-.14*go, arm_left=mix(left,AIM,go),
                 arm_right=mix((1.95-.65*tap,.60),(2.35,1.25),go), jaw=.42*go, wing=.35*go, tail=.25*tap)
    elif clip=='jump':
        hop=pulse(t,.32,1.55); crouch=pulse(t,0,.42)+.8*pulse(t,1.45,1.95); cheer=hold(t,.15,.55,1.5,1.95)
        r.update(air=.85*hop, y=-.13*crouch, lean=.14*crouch, nod=-.22*cheer, jaw=.55*cheer,
                 arm_left=mix(left,(2.30,1.42),cheer), arm_right=mix(right,(2.30,1.42),cheer),
                 wing=.55*math.sin(6*p)*hop, legs=(-.42*hop,.30*hop), tail_lift=.25*hop)
    elif clip=='bow':
        bow=hold(t,.15,1.0,1.9,2.8)
        r.update(lean=.78*bow, nod=.22*bow, arm_left=mix(left,(.95,1.45),bow), arm_right=mix(right,(1.15,-.45),bow),
                 wing=.22*bow, sweep=-.55*bow, tail_lift=.30*bow)
    elif clip=='nod':
        yes=math.sin(p/2)**2
        r.update(y=-.03*yes*(1-math.cos(4*p))/2, nod=.20*math.sin(2*p)*yes, tilt=.08*math.sin(p),
                 arm_right=mix(right,(1.85+.22*math.sin(4*p),.45),yes), jaw=.14*yes, tail=.25*math.sin(p))
    elif clip=='peek':
        wave=hold(t,1.0,1.5,3.3,3.85); lookout=pulse(t,0,1.5)
        r.update(lean=.12*lookout, look=.22*lookout, tilt=.16*wave, roll=.05*wave, jaw=.26*wave,
                 arm_right=mix(right,(2.25+.25*math.sin(6*p),1.42),wave), tail=.25*math.sin(2*p)*wave)
    elif clip=='stumble':
        trip=pulse(t,.45,1.65); recover=pulse(t,1.5,2.8)
        r.update(lean=.62*trip-.10*recover, nod=-.25*trip-.10*recover, jaw=.30*trip+.12*recover,
                 roll=.10*math.sin(3*p)*trip,
                 arm_left=mix(left,(2.0+.35*math.sin(5*p),.95),trip), arm_right=mix(right,(2.0-.35*math.sin(5*p),.95),trip),
                 legs=(-.50*trip,.42*trip), lifts=(0.,.22*trip), wing=.5*math.sin(5*p)*trip, sweep=-.40*trip, tail_lift=.40*trip)
    elif clip=='sneeze':
        inhale=pulse(t,0,.95); sneeze=pulse(t,.78,1.25); surprise=pulse(t,1.1,2.6)
        r.update(lean=-.18*inhale+.38*sneeze-.08*surprise, nod=-.22*inhale+.25*sneeze-.08*surprise,
                 jaw=.25*inhale+.45*sneeze+.18*surprise, y=-.06*sneeze,
                 arm_left=mix(left,(.55,1.0),max(inhale,sneeze)), arm_right=mix(right,(1.35,.75),max(sneeze,surprise)),
                 wing=.45*surprise, tail_lift=.35*sneeze)
    elif clip=='chase':
        run=4*p
        r.update(x=.55*math.cos(p), z=.55*math.sin(p), turn=math.pi/2-p, lean=.20, nod=-.12,
                 y=.03*(1-math.cos(2*run)), jaw=.22+.12*math.sin(2*p),
                 arm_left=(1.55+.12*math.sin(run),.12), arm_right=(1.55-.12*math.sin(run),.12),
                 legs=(-.42*math.sin(run),.42*math.sin(run)),
                 lifts=(.16*max(0,math.cos(run)),.16*max(0,-math.cos(run))), tail=.35*math.sin(2*p))
    elif clip in ('sleep','wake'):
        # Sits down, tucks the tail around himself and nods off.
        sit=smooth(t/2.2) if clip=='sleep' else 1-smooth((t-.35)/1.35)
        stretch=pulse(t,.75,1.95) if clip=='wake' else 0
        r.update(y=-.27*sit, lean=.16*sit-.08*stretch, nod=.36*sit-.22*stretch, tilt=.20*sit,
                 legs=(-1.25*sit,-1.25*sit), arm_left=mix(left,(.75,-.05),sit), arm_right=mix(right,(.75,-.05),sit),
                 wing=-.12*sit+.45*stretch, tail=-1.75*sit, tail_lift=.20*sit, jaw=.42*stretch)
        if stretch:
            r['arm_left']=mix(r['arm_left'],(2.3,1.4),stretch); r['arm_right']=mix(r['arm_right'],(2.3,1.4),stretch)
    elif clip=='guitar':
        # The tail is the guitar: one paw at the neck, the other strums.
        r.update(lean=-.14+.05*math.sin(2*p), y=-.05*(1-math.cos(4*p))/2, nod=.14*math.sin(4*p), tilt=.10*math.sin(p),
                 arm_left=(1.05+.06*math.sin(2*p),.85), arm_right=(.95+.22*math.sin(8*p),-.60),
                 jaw=.24+.14*math.sin(2*p), wing=.10*math.sin(2*p), tail=-2.10+.05*math.sin(2*p), tail_lift=.10)
    elif clip=='sad':
        # Everything hangs; once per loop he looks up, tilts his head and asks.
        plea=hold(t,1.3,2.0,3.6,4.4); breath=(1-math.cos(2*p))/2
        r.update(y=-.05-.015*breath, lean=.17-.06*plea, nod=.40-.30*plea, tilt=.06+.26*plea, roll=.03*math.sin(p),
                 arm_left=mix((.30,.30),(1.05,-.12),plea), arm_right=mix((.24,.34),(1.05,-.12),plea),
                 jaw=.10*pulse(t,2.1,2.7)+.12*pulse(t,2.7,3.4), wing=-.24+.06*plea, sweep=-.12,
                 tail=.10*math.sin(p), tail_lift=-.10)
    return r


FIGURES = {}


def figure(clip,t):
    """All node transforms for one instant: {name: (translation, Quaternion)}."""
    key=(clip,t)
    if key in FIGURES: return FIGURES[key]
    r=rig(clip,t); out={}
    turn=lambda axis,angle: Quaternion(axis,angle)
    heading=turn((0,1,0),r['turn'])
    hips=heading@turn((0,0,1),r['lean'])@turn((1,0,0),r['roll'])
    at=Vector(base['body'])+Vector((r['x'],r['y']+r['air'],r['z']))
    for name in base:
        tr,q=Vector(base[name]),Quaternion()
        if name=='body': tr,q=at,hips
        elif name=='head': q=turn((0,1,0),r['look'])@turn((0,0,1),r['nod'])@turn((1,0,0),r['tilt'])
        elif name=='jaw': q=turn((0,0,1),max(0.,r['jaw']))
        elif name=='tail': q=turn((0,1,0),r['tail'])@turn((0,0,1),r['tail_lift'])
        elif name.startswith('wing_'): q=turn((0,0,1),r['sweep'])@turn((1,0,0),(1 if name.endswith('left') else -1)*r['wing'])
        elif name.startswith('front_'):
            side=1 if name.endswith('left') else -1
            q=arm_turn(*r['arm_'+name[6:]],side)@arm_turn(*ARM_REST,side).inverted()
        elif name.startswith('back_'):
            # Legs ignore the lean of the hips; their feet stay on the floor
            # (or at the hop height) instead of following the body bob.
            i=0 if name.endswith('left') else 1
            stand=heading@turn((0,0,1),r['legs'][i]); m=stand.to_matrix()
            sole=min((m@v.co).y for v in parts[name].data.vertices)
            hip=at+hips@tr
            wanted=.005+r['air']+r['lifts'][i]
            q=hips.inverted()@stand
            tr=tr+hips.inverted()@Vector((0,wanted-sole-hip.y,0))
        out[name]=(tr,q)
    FIGURES[key]=out
    return out

def pose(name,clip,t):
    tr,q=figure(clip,t)[name]
    return list(tr),[q.x,q.y,q.z,q.w]

# Swappable eye nodes and the twinkling star use uniform scale tracks.
# Hidden faces collapse to a 0.001 scale (the loader rejects 0).
FACES = ('face_open', 'face_happy', 'face_closed')
HIDDEN = 0.001


def face_of(clip, t):
    windows = {
        'idle': [(1.68, 1.86, 'face_closed')],  # one blink per loop
        'fire': [(0.55, 2.15, 'face_happy')],
        'bow': [(0.55, 2.55, 'face_closed')],
        'peek': [(1.2, 3.8, 'face_happy')],
        'stumble': [(0.65, 1.5, 'face_closed')],
        'sneeze': [(0.45, 1.22, 'face_closed')],
        'sleep': [(1.15, 99, 'face_closed')],
        'wake': [(0, 1.0, 'face_closed')],
        'sad': [(0, 1.35, 'face_closed'), (4.2, 99, 'face_closed')],
    }
    if clip in ('bob', 'jump', 'nod', 'guitar', 'lap'):
        return 'face_happy'
    for start, end, face in windows.get(clip, []):
        if start <= t <= end:
            return face
    return 'face_open'


# The left paw carries the microphone, except while both paws are busy or resting.
MIC_CLIPS = tuple(c for c in durations if c not in ('chase', 'sleep', 'wake', 'guitar', 'sad'))


def scale_of(name, clip, t):
    if name == 'prop_mic':
        return 1.0 if clip in MIC_CLIPS else HIDDEN
    if name in FACES:
        if face_of(clip, t) != name:
            return HIDDEN
        # Wide-eyed right after a sneeze or a stumble, and when he pleads.
        surprised = (clip == 'sneeze' and 1.25 <= t <= 2.3) or (clip == 'stumble' and 1.5 <= t <= 2.2) or clip == 'sad'
        return 1.18 if surprised and name == 'face_open' else 1.0
    if name == 'tail_star':  # twinkles about once a second
        cycles = max(1, round(durations[clip]))
        return 1.0 + 0.06 * math.sin(2 * math.pi * cycles * t / durations[clip])
    return None


def soft_colors(mesh):
    """Fabric vertex colors: area-weighted face average, then two smoothing
    passes over fabric neighbors, so ember/cream/blush seams read as soft
    plush transitions instead of jagged per-face edges."""
    acc={}
    for poly in mesh.polygons:
        if poly.material_index in SOFT and poly.area>0:
            c=colors[poly.material_index]
            for v in poly.vertices:
                a=acc.setdefault(v,[0.,0.,0.,0.])
                for i in range(3): a[i]+=c[i]*poly.area
                a[3]+=poly.area
    col={v:[a[i]/a[3] for i in range(3)] for v,a in acc.items()}
    nbr={v:[] for v in col}
    for e in mesh.edges:
        a,b=e.vertices
        if a in col and b in col:
            nbr[a].append(b); nbr[b].append(a)
    for _ in range(2):
        col={v:[(c[i]+sum(col[n][i] for n in nbr[v])/len(nbr[v]))/2 if nbr[v] else c[i] for i in range(3)] for v,c in col.items()}
    return col

# Build explicit GLB data, including per-vertex color and one primitive per part.
bin_data=bytearray()
doc={'asset':{'version':'2.0','generator':'Dracanto export-dragon.py'},'scene':0,'scenes':[{'nodes':[0]}],
     'nodes':[],'meshes':[],'accessors':[],'bufferViews':[],
     'materials':[{'name':'Matte vertex colors','pbrMetallicRoughness':{'baseColorFactor':[1,1,1,1],'metallicFactor':0,'roughnessFactor':.88}}], 'animations':[]}
def accessor(data,kind,component=5126):
    while len(bin_data)%4: bin_data.append(0)
    width={'SCALAR':1,'VEC3':3,'VEC4':4}[kind]
    flat=data if width==1 else [v for row in data for v in row]
    raw=struct.pack('<'+('f' if component==5126 else 'I')*len(flat),*flat)
    vi=len(doc['bufferViews']); doc['bufferViews'].append({'buffer':0,'byteOffset':len(bin_data),'byteLength':len(raw)})
    bin_data.extend(raw)
    a={'bufferView':vi,'componentType':component,'count':len(data),'type':kind}
    if component==5126:
        rows=[[v] for v in data] if width==1 else data
        a['min']=[min(r[i] for r in rows) for i in range(width)]
        a['max']=[max(r[i] for r in rows) for i in range(width)]
    doc['accessors'].append(a)
    return len(doc['accessors'])-1
names=json.loads(scene['export_order'])
triangles=0
for name in names:
    node={'name':name,'translation':base[name]}
    children=[names.index(n) for n,p in parents.items() if p==name]
    if children: node['children']=children
    if name in parts:
        mesh=parts[name].data; mesh.calc_loop_triangles()
        positions=[]; normals=[]; vertex_colors=[]; indices=[]
        soft=soft_colors(mesh)
        # Duplicate only across hard material boundaries; fabric seams share one
        # blended vertex color. Preserve smooth vertex normals.
        lookup={}
        for tri in mesh.loop_triangles:
            material=mesh.polygons[tri.polygon_index].material_index
            for v in tri.vertices:
                color=colors[material]
                if material in SOFT and v in soft:
                    color=tuple(soft[v])+(1.0,)
                    key=(v,'soft')
                else:
                    key=(v,tuple(color))
                if key not in lookup:
                    lookup[key]=len(positions)
                    positions.append(list(mesh.vertices[v].co)); normals.append(list(mesh.vertices[v].normal)); vertex_colors.append(color)
                indices.append(lookup[key])
        triangles+=len(indices)//3
        attrs={'POSITION':accessor(positions,'VEC3'),'NORMAL':accessor(normals,'VEC3'),'COLOR_0':accessor(vertex_colors,'VEC4')}
        node['mesh']=len(doc['meshes'])
        doc['meshes'].append({'name':name,'primitives':[{'attributes':attrs,'indices':accessor(indices,'SCALAR',5125),'material':0,'mode':4}]})
    doc['nodes'].append(node)

frame_offset=1
lift={}
SOLID=('body','head','jaw','front_left','front_right','back_left','back_right','wing_left','wing_right','tail','tail_star')
for clip,duration in durations.items():
    times=[duration*i/48 for i in range(49)]
    anim={'name':clip,'samplers':[],'channels':[]}
    time_accessor=accessor(times,'SCALAR')
    scene.timeline_markers.new(clip,frame=frame_offset)
    sampled=[{name:pose(name,clip,t) for name in names} for t in times]
    for poses in sampled:
        world={}
        for name in names:
            tr,r=poses[name]
            local=Matrix.Translation(Vector(tr))@Quaternion((r[3],r[0],r[1],r[2])).to_matrix().to_4x4()
            world[name]=world[parents[name]]@local if name in parents else local
        # Nothing may sink into the floor (a swinging tail, a paw while seated).
        # Hidden nodes are collapsed at runtime and do not count.
        lowest=min((world[name]@v.co).y for name,mesh in parts.items()
                   if name in SOLID or (name=='prop_mic' and clip in MIC_CLIPS) for v in mesh.data.vertices)
        lift[clip]=max(lift.get(clip,0.),.005-lowest)
        poses['body'][0][1]+=max(0,.005-lowest)
    for ni,name in enumerate(names):
        transforms=[poses[name] for poses in sampled]
        for path,ix,kind in [('translation',0,'VEC3'),('rotation',1,'VEC4')]:
            ai=accessor([v[ix] for v in transforms],kind)
            si=len(anim['samplers']); anim['samplers'].append({'input':time_accessor,'output':ai,'interpolation':'LINEAR'})
            anim['channels'].append({'sampler':si,'target':{'node':ni,'path':path}})
        scales=[scale_of(name,clip,t) for t in times]
        if scales[0] is not None:
            ai=accessor([[v,v,v] for v in scales],'VEC3')
            # Expressions swap crisply (STEP); the star twinkles smoothly.
            si=len(anim['samplers']); anim['samplers'].append({'input':time_accessor,'output':ai,'interpolation':'STEP' if name in FACES or name == 'prop_mic' else 'LINEAR'})
            anim['channels'].append({'sampler':si,'target':{'node':ni,'path':'scale'}})
        for t,(tr,q) in zip(times,transforms):
            o=objects[name]; o.location=tr; o.rotation_quaternion=(q[3],q[0],q[1],q[2])
            frame=frame_offset+t*30
            o.keyframe_insert('location',frame=frame)
            o.keyframe_insert('rotation_quaternion',frame=frame)
            sc=scale_of(name,clip,t)
            if sc is not None:
                o.scale=(sc,sc,sc); o.keyframe_insert('scale',frame=frame)
    doc['animations'].append(anim)
    frame_offset+=math.ceil(duration*30)+15
scene.render.fps=30
scene.frame_end=frame_offset
scene.frame_set(1)
while len(bin_data)%4: bin_data.append(0)
doc['buffers']=[{'byteLength':len(bin_data)}]
raw=json.dumps(doc,separators=(',',':')).encode()
raw+=b' '*((-len(raw))%4)
glb=struct.pack('<III',0x46546c67,2,12+8+len(raw)+8+len(bin_data))+struct.pack('<II',len(raw),0x4e4f534a)+raw+struct.pack('<II',len(bin_data),0x004e4942)+bin_data
assert triangles<=24000 and len(glb)<=5*1024*1024
(OUT/'dragon.glb').write_bytes(glb)
(OUT/'clips.json').write_text(json.dumps({'version':1,'socket':'mouth_socket','fire_start':.65,'fire_end':2.05},indent=2)+'\n')
# Save only what belongs to the scene.
for o in list(bpy.data.objects):
    if o.name not in scene.objects: bpy.data.objects.remove(o,do_unlink=True)
bpy.ops.outliner.orphans_purge(do_recursive=True)
scene.world=bpy.data.worlds.new('Studio')
scene.world.color=(.15,.15,.15)
bpy.context.preferences.filepaths.save_version=0
bpy.ops.wm.save_as_mainfile(filepath=str(ROOT/'art/dragon/dragon.blend'),compress=True)
print(json.dumps({'triangles':triangles,'nodes':len(names),'primitives':len(doc['meshes']),'bytes':len(glb),'turned_outward':turned,
                  'floor_lift':{c:round(v,3) for c,v in lift.items() if v>.001}}))
