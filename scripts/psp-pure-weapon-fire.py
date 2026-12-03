#!/usr/bin/env python3
"""Fire one weapon from Pure's player craft in a running Time Trial, and photograph the frames after it.

The Pure half of `psp-weapon-pair.py`, measured 2026-10-08 on PPSSPP 1.20.4 (Pure USA, UCUS98612):
walk the front end by hand to a Time Trial (Venom, Alpha league, Vineta K, Feisar), pause, RESTART,
then run this while the countdown is still on. It holds cross, counts `Ship_UpdateWeapons`
(`0x0892935c`) hits (one per game update, about 30 a second here), and at hit `--skip` writes the
weapon id into the holder's `+0x1d8` (`*(ship+0xd0)`) and sets the fire byte at
`*(*(ship+200)+0x48)+0x15`. Weapon ids: 1 Rocket, 2 Missile, 3 Quake, 4 Disruptor, 5 Turbo,
6 Shield, 7 Autopilot, 8 Plasma, 9 Mine, 10 Bomb (`docs/ghidra/functions/psp-pure-usa/weapons.md`).
Fired from a RESTART the moment the countdown starts, `--skip 150` is 0.3 s after GO (craft nearly stationary)
and `--skip 205` is 2.2 s after GO (233 km/h); the Quake pair of 2026-10-12 used both.
Screenshots are taken of the Xvfb root with ImageMagick `import`, the CPU stopped on each hit.

    uv run --with websocket-client scripts/psp-pure-weapon-fire.py 9 data/scratch/<lane>/emu/mine \
        --port 45498 --display :98 --skip 150 --frames 36 --every 1
"""
import sys,time,subprocess,argparse,base64,importlib.util,os
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from ppsspp_debugger import Debugger
SHIP_UPDATE_WEAPONS=0x0892935c
ap=argparse.ArgumentParser()
ap.add_argument('weapon',type=int); ap.add_argument('out')
ap.add_argument('--lead',type=float,default=0.0)
ap.add_argument('--skip',type=int,default=0)
ap.add_argument('--frames',type=int,default=40)
ap.add_argument('--every',type=int,default=2)
ap.add_argument('--port',type=int,default=45498)
ap.add_argument('--display',default=':98')
ap.add_argument('--state',help='a .ppst to restore into slot 2 first (with --home); the window is then set to its native 480x272 and every shot is a crop of it')
ap.add_argument('--home',help='the instance HOME, for --state')
ap.add_argument('--dump-at',default='',help='frame indices (after the fire) at which to ask for a GE dump (`gpu.record.dump`, census with psp-ge-dump.py); -1 is the control, the update before the fire')
a=ap.parse_args()
HERE=Path(__file__).resolve().parent
crop=None
if a.state:
    spec=importlib.util.spec_from_file_location("absorb_frames",HERE/"psp-pure-absorb-frames.py")
    absorb=importlib.util.module_from_spec(spec); spec.loader.exec_module(absorb)
    d0=Debugger(a.port)
    if d0.is_stepping():
        d0.call("cpu.resume"); time.sleep(1.0)
    d0.close()
    absorb.native_window()
    subprocess.run(["uv","run","--with","websocket-client","python3",str(HERE/"psp-state.py"),"--port",str(a.port),"--home",a.home,"load","2","--file",a.state,"--serial",absorb.SERIAL],check=True,env={**os.environ,"DISPLAY":a.display})
    crop=absorb.native_window()
d=Debugger(a.port)
dump_frames=[int(v) for v in a.dump_at.split(',') if v]
replies=[]
_recv=d._recv
def spy():
    m=_recv()
    if m and m.get("event")=="gpu.record.dump" and "uri" in m: replies.append(m)
    return m
d._recv=spy
asked=[]
def shoot(path):
    if crop: absorb.shot(a.display,crop,path)
    else: subprocess.run(['import','-window','root',str(path)],env={'DISPLAY':a.display,'PATH':'/usr/bin'})
def gpr():
    r=d.call('cpu.getAllRegs'); c=next(c for c in r['categories'] if c['name']=='GPR')
    return dict(zip(c['registerNames'],c['uintValues']))
import json,math,struct
SHIP_UPDATE_CRAFT=0x0892d214
body=None
if a.state:
    # the body's address, learned from one `Ship_UpdateCraft` stop (a v1.20.4 debugger fires only the most recently added breakpoint)
    for _ in d.each_hit(SHIP_UPDATE_CRAFT,1,timeout=60.0):
        body=gpr()['a1']
poses=[]
def pose(i):
    rows=struct.unpack("<12f",d.read(body,48)); pos=struct.unpack("<3f",d.read(body+0x30,12)); vel=struct.unpack("<3f",d.read(body+0x180,12))
    poses.append({"frame":i,"right":rows[0:3],"up":rows[4:7],"fwd":rows[8:11],"pos":pos,"vel":vel,"speed":math.sqrt(sum(c*c for c in vel))})
d.hold(cross=True)
time.sleep(a.lead)
for j,_ in d.each_hit(SHIP_UPDATE_WEAPONS, a.skip+a.frames+1):
    i=j-a.skip
    if i<-1: continue
    if i in dump_frames: asked.append((i,d.send("gpu.record.dump")))
    while replies and asked:
        n,_=asked.pop(0); _,b64=replies.pop(0)["uri"].split(",",1)
        Path(f'{a.out}-ge{n:+03d}.ppdmp').write_bytes(base64.b64decode(b64))
    if i<0:
        if body: pose(i)
        shoot(f'{a.out}-{i:03d}.png'); continue
    if i==0:
        ship=gpr()['a0']
        holder=d.read_u32(ship+0xd0); rec=d.read_u32(d.read_u32(ship+200)+0x48)
        print('ship',hex(ship),'holder',hex(holder),'rec',hex(rec),'held',d.read_u32(holder+0x1d8),flush=True)
        d.write_u32(holder+0x1d8,a.weapon)
        d.write(rec+0x15,bytes([1]))
    if body: pose(i)
    if i % a.every==0:
        shoot(f'{a.out}-{i:03d}.png')
if poses: Path(f'{a.out}-poses.jsonl').write_text(''.join(json.dumps(r)+'\n' for r in poses))
d.hold(cross=False)
d.resume()
