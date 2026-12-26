#!/usr/bin/env python3
"""Draws the Kvarts cursor theme into cursors/kvarts: the Xcursor files every program reads, and the SVG ones KWin
prefers (sharp at any size and scale). The result is committed, so that installing needs neither rsvg-convert nor Pillow.
Change a drawing here, then run this file."""
import json, math, shutil, struct, subprocess, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from PIL import Image

OUT=Path(__file__).parent/'kvarts'
CANVAS,NOMINAL=32,24            # as in Breeze: a cursor of size 24 is drawn on 32 px, with room around it
SIZES=[24,30,36,48,60,72,96]
TURNING=[24,36,48]              # the turning ones have many frames, so fewer sizes
FRAMES,DELAY=24,45
F,L='#141416','#f2f2f2'
def svg(b): return f'<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32">{b}</svg>'
# arrow: a symmetric dart, left side vertical, the back notched inwards, every corner an arc
def rounded(p,rs):
    o='';n=len(p)
    for i,(r,c) in enumerate(zip(rs,p)):
        q=p[i-1];t=p[(i+1)%n]
        u=[(q[k]-c[k])/math.dist(q,c) for k in(0,1)];v=[(t[k]-c[k])/math.dist(t,c) for k in(0,1)]
        h=math.acos(u[0]*v[0]+u[1]*v[1])/2;m=r/math.tan(h);turn=int(u[0]*v[1]-u[1]*v[0]<0)  # 0 at the notch, which bends the other way
        o+=f'{"L" if o else "M"}{c[0]+u[0]*m:.2f} {c[1]+u[1]*m:.2f}A{r} {r} 0 0 {turn} {c[0]+v[0]*m:.2f} {c[1]+v[1]*m:.2f}'
    return o+'Z'
def arrow(x=6.5,y=3.6,l=24,a=49.5,d=18.1):
    r=math.radians; p=[(x,y),(x+l*math.sin(r(a)),y+l*math.cos(r(a))),(x+d*math.sin(r(a/2)),y+d*math.cos(r(a/2))),(x,y+l)]
    return f'<path d="{rounded(p,[1.3,1.6,2.6,1.6])}" fill="{F}" stroke="{L}" stroke-width="1.6"/>'
def hand(fingers,palm,lines,o=1.2):
    def layer(c,e): return ''.join(f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w+e:.2f}" stroke-linecap="round"/>' for w,d in fingers)+f'<path d="{palm}" fill="{c}" stroke="{c}" stroke-width="{.6+e:.2f}" stroke-linejoin="round"/>'
    return layer(L,2*o)+layer(F,0)+f'<path d="{lines}" fill="none" stroke="{L}" stroke-width="1.15" stroke-linecap="round"/>'
PALM='M10.8 14.6Q17 11.8 24.7 14.4C25.1 18 24.2 20.6 22.8 22.8C22 24.1 21.7 25.2 21.6 26.6Q17.4 27.5 13.6 26.6C13.2 25 11.8 23.8 10.2 22.2C10.2 19 10.4 17 10.8 14.6Z'
FOLDS='M14.5 16.6V21.4M17.7 16.6V21.4M20.9 16.6V21.4'
THUMB=(3.4,'M5.7 15.7Q8 16.6 9.4 19Q10.4 21 12.4 22.6')
grab=hand([(3.3,'M9.7 8.9Q10.6 11.4 12.4 15.5'),(3.4,'M14.7 7.3L15.1 15'),(3.4,'M19.4 7.6L19.2 15'),(3.1,'M23.9 9.8L23.2 16'),THUMB],PALM,FOLDS)
pointer=hand([(3.4,'M10.2 4.9Q10.9 9.4 12.5 16'),(3.4,'M15.1 11V15'),(3.4,'M19.4 11.3V15'),(3.1,'M23.6 12.9L23.2 16'),THUMB],PALM,FOLDS)
grabbing=hand([(3.4,'M10.9 12.2L11.8 16'),(3.4,'M15.1 11.2V15'),(3.4,'M19.4 11.4V15'),(3.1,'M23.6 13L23.2 16'),(3.3,'M8 17.4Q8.4 20 11.6 22')],PALM,FOLDS)
# lay: strokes and filled parts under one common outline; an item is (path, width, filled)
def lay(items,o=1.2,t=''):
    g=lambda c,e:''.join(f'<path d="{d}" fill="{c if f else "none"}" stroke="{c}" stroke-width="{w+e:.2f}" stroke-linecap="round" stroke-linejoin="round"/>' for d,w,f in items)
    return f'<g{t}>{g(L,2*o)}{g(F,0)}</g>'
rot=lambda a:f' transform="rotate({a} 16 16)"'
# resizing: small darts like the arrow, flying apart from the point being held; a bar in place of the dot is a border
def dart(k,l=11,d=7.2,tip=2.4):
    h=math.radians(31);x,w=tip+l*math.cos(h),l*math.sin(h);c,n=[(1,0),(0,1),(-1,0),(0,-1)][k]
    p=[(16+(u-16)*c-v*n,16+(u-16)*n+v*c) for u,v in((tip,0),(x,-w),(tip+d,0),(x,w))]
    return rounded(p,[.5,.6,1,.6]),.4,1
DOT=('M16 16V16.01',3,0)
double=lambda a:lay([dart(0),dart(2),DOT],t=rot(a))
split=lambda a:lay([dart(0),dart(2),('M16 10.5V21.5',2,0)],t=rot(a))
ibeam=lambda a:lay([('M16 8V24M12.4 5.4Q16 5.4 16 8.6Q16 5.4 19.6 5.4M12.4 26.6Q16 26.6 16 23.4Q16 26.6 19.6 26.6M14.2 16H17.8',1.9,0)],1.1,rot(a))
small=lambda k:f'<g transform="translate(6.6 4) scale({k}) translate(-6.6 -4)">{arrow()}</g>'
ink=lambda d,w=1.7,c=L:f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>'
disc=lambda x,y,r:f'<circle cx="{x}" cy="{y}" r="{r}" fill="{F}" stroke="{L}" stroke-width="1.3"/>'
badge=lambda d:small(.76)+disc(23,23,6.3)+ink(d)
zoom=lambda d:lay([('M19.5 19.5L25.6 25.6',3.4,0),('M14 6A8 8 0 1 0 14 22A8 8 0 1 0 14 6Z',1,1)])+ink(d)
def swirl(x,y,R,turn):
    P=lambda k:(x+R*math.cos(math.radians(-103+60*k)),y+R*math.sin(math.radians(-103+60*k)))
    s='';q=R*.71
    for k,c in enumerate(['#1c9cf0','#45c52b','#fdd106','#fb9a12','#fb4a3e','#b95fd6']):
        (a,b),(u,v)=P(k),P(k+1)
        s+=f'<path d="M{x} {y}A{q:.2f} {q:.2f} 0 0 0 {a:.2f} {b:.2f}A{R} {R} 0 0 1 {u:.2f} {v:.2f}A{q:.2f} {q:.2f} 0 0 1 {x} {y}Z" fill="{c}" stroke="{c}" stroke-width=".15"/>'
    return f'<g transform="rotate({turn:g} {x} {y})">{s}</g>'
ball=lambda turn:f'<circle cx="16" cy="16" r="13.4" fill="{L}"/><circle cx="16" cy="16" r="12.5" fill="{F}"/>'+swirl(16,16,11,turn)
T=[ # name, hotspot, drawing (a function of the angle, if it turns)
('arrow',(7,4),arrow()),
('pointer',(10,3),pointer),
('grab',(17,16),grab),
('grabbing',(17,16),grabbing),
('text',(16,16),ibeam(0)),
('vertical-text',(16,16),ibeam(90)),
('wait',(16,16),ball),
('progress',(7,4),lambda turn:small(.62)+disc(21.6,21.8,8.1)+swirl(21.6,21.8,6.6,turn)),
('crosshair',(16,16),lay([('M16 5V27M5 16H27',1.5,0)],1)),
('cell',(16,16),lay([('M16 9V23M9 16H23',3.8,0)])),
('move',(16,16),lay([dart(k,8,5.4) for k in range(4)]+[DOT])),
('not-allowed',(16,16),disc(16,16,11.6)+'<circle cx="16" cy="16" r="7.4" fill="none" stroke="#f0544a" stroke-width="2.6"/>'+ink('M10.9 10.9L21.1 21.1',2.6,'#f0544a')),
('ew-resize',(16,16),double(0)),
('ns-resize',(16,16),double(90)),
('nwse-resize',(16,16),double(45)),
('nesw-resize',(16,16),double(-45)),
('col-resize',(16,16),split(0)),
('row-resize',(16,16),split(90)),
('copy',(7,4),badge('M23 20V26M20 23H26')),
('alias',(7,4),badge('M20.4 25.4Q20.6 21.8 25 21.8M23.2 19.8L25.2 21.8L23.2 23.8')),
('help',(7,4),badge('M21.2 21.4Q21.2 19.6 23 19.6Q24.9 19.6 24.9 21.3Q24.9 22.5 23 23.5M23 26.2V26.3')),
('context-menu',(7,4),badge('M20.4 21H25.6M20.4 23H25.6M20.4 25H25.6').replace('stroke-width="1.7"','stroke-width="1.1"')),
('zoom-in',(14,14),zoom('M14 10.6V17.4M10.6 14H17.4')),
('zoom-out',(14,14),zoom('M10.6 14H17.4'))]

ALIASES={
'arrow':'default left_ptr top_left_arrow right_ptr center_ptr up-arrow up_arrow size-bdiag size-fdiag size-hor size-ver wayland-cursor x-cursor X_cursor pirate',
'pointer':'hand1 hand2 pointing_hand 9d800788f1b08800ae810202380a0822 e29285e634086352946a0e7090d73106',
'grab':'openhand',
'grabbing':'closedhand dnd-move dnd-none 4498f0e0c1937ffe01fd06f973665830 9081237383d90e509aa00f00170e968f fcf21c00b30f7e3f83fe0dfd12e71cff',
'text':'ibeam xterm',
'wait':'watch',
'progress':'left_ptr_watch half-busy 00000000000000020006000e7e9ffc3f 08e8e1c95fe2fc01f976f1e063a24ccd 3ecb610c1bf2410f44200f48c40d3599',
'crosshair':'cross tcross cross_reverse diamond_cross color-picker pencil draft',
'cell':'plus',
'move':'fleur size_all all-scroll',
'not-allowed':'no-drop dnd-no-drop forbidden circle crossed_circle 03b6e0fcb3499374a867c041f52298f0',
'ew-resize':'size_hor e-resize w-resize h_double_arrow sb_h_double_arrow left_side right_side',
'ns-resize':'size_ver n-resize s-resize v_double_arrow sb_v_double_arrow top_side bottom_side 00008160000006810000408080010102',
'nwse-resize':'size_fdiag nw-resize se-resize fd_double_arrow top_left_corner bottom_right_corner',
'nesw-resize':'size_bdiag ne-resize sw-resize bd_double_arrow top_right_corner bottom_left_corner',
'col-resize':'split_h','row-resize':'split_v',
'copy':'dnd-copy 1081e37283d90000800003c07f3ef6bf 6407b0e94181790501fd1e167b474872 b66166c04f8c3109214a4fbd64a50fc8',
'alias':'link dnd-link 3085a0e285430894940527032f8b26df 640fb0e74195791501fd1ed57b41487f a2a266d0498c3104214a47bd64ab0fc8',
'help':'left_ptr_help question_arrow whats_this dnd-ask 5c6cd98b3f3ebcb1f9c7f1c204630408 d9ce0ab605698f320427677b458ad60b',
}

def raster(job):
    text,px=job
    with tempfile.NamedTemporaryFile(suffix='.png') as f:
        subprocess.run(['rsvg-convert','-w',str(px),'-h',str(px),'-o',f.name],input=text.encode(),check=True)
        rgba=Image.open(f.name).convert('RGBA')
    # Xcursor wants premultiplied B G R A
    return b''.join(bytes(((b*a+127)//255,(g*a+127)//255,(r*a+127)//255,a)) for r,g,b,a in struct.iter_unpack('4B',rgba.tobytes()))

def xcursor(images):
    """images: (nominal size, px, hotspot, delay, pixels), sizes together and frames in order"""
    toc=chunks=b'';at=16+12*len(images)
    for size,px,(x,y),delay,data in images:
        toc+=struct.pack('<3I',0xfffd0002,size,at+len(chunks))
        chunks+=struct.pack('<9I',36,0xfffd0002,size,1,px,px,x,y,delay)+data
    return b'Xcur'+struct.pack('<3I',16,0x10000,len(images))+toc+chunks

def main():
    shutil.rmtree(OUT,ignore_errors=True)
    flat,scalable=OUT/'cursors',OUT/'cursors_scalable'
    flat.mkdir(parents=True)
    pool=ThreadPoolExecutor()
    for name,hot,d in T:
        turns=callable(d)
        frames=[svg(d(360/FRAMES*i)) for i in range(FRAMES)] if turns else [svg(d)]
        sizes=TURNING if turns else SIZES
        delay=DELAY if turns else 0
        jobs=[(s,round(s*CANVAS/NOMINAL),f) for s in sizes for f in frames]
        pixels=pool.map(raster,[(f,px) for _,px,f in jobs])
        (flat/name).write_bytes(xcursor([(s,px,[round(v*px/CANVAS) for v in hot],delay,data) for (s,px,_),data in zip(jobs,pixels)]))
        folder=scalable/name;folder.mkdir(parents=True)
        meta=[]
        for i,f in enumerate(frames):
            file=f'{name}-{i+1:02}.svg' if turns else f'{name}.svg'
            (folder/file).write_text(f)
            meta.append(dict(filename=file,hotspot_x=hot[0],hotspot_y=hot[1],nominal_size=NOMINAL)|(dict(delay=delay) if turns else {}))
        (folder/'metadata.json').write_text(json.dumps(meta,indent=1))
        for alias in ALIASES.get(name,'').split():
            (flat/alias).symlink_to(name);(scalable/alias).symlink_to(name)
    (OUT/'index.theme').write_text('[Icon Theme]\nName=Kvarts\nComment=Dark cursors with a light edge\nInherits=breeze_cursors\n')

if __name__=='__main__': main()
