"""Read the 2048 hull sun-occlusion atlas out of one RenderDoc capture of Vita3K.

Run it inside qrenderdoc (the standalone python module is not packaged):

    OAG_RDC=frame.rdc OAG_RDC_OUT=outdir DISPLAY=:94 env -u WAYLAND_DISPLAY \\
        qrenderdoc --ui-python scripts/vita3k-rdc-atlas.py

It finds every draw whose colour target is 128 x 128 (the atlas: `R8_UNORM`), logs each draw's viewport, scissor,
blend, depth and cull state and its bound textures to `outdir/atlas.txt`, and writes the target's texels (row 0 first,
one byte each, 16384 bytes) as `outdir/atlas_first_<id>.bin` (after the first draw, the clear quad) and
`outdir/atlas_<id>.bin` (after the last draw, what the hull samples). It exits qrenderdoc when done. Needs a display
with GL (Xvfb segfaults qrenderdoc; the weston + Xwayland pair of `vita3k-drive.py display` works).
`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "Read from a RenderDoc capture".
"""
import renderdoc as rd, os, struct
OUT=os.environ['OAG_RDC_OUT']; os.makedirs(OUT,exist_ok=True)
log=open(OUT+'/atlas.txt','w')
def P(*a):
    log.write(' '.join(str(x) for x in a)+'\n'); log.flush()
def work(ctrl):
    try:
        textures={t.resourceId:t for t in ctrl.GetTextures()}
        P('textures',len(textures))
        for rid,t in textures.items():
            if t.width==128 and t.height==128:
                P('tex128',int(rid),t.format.Name(),'mips',t.mips,'arr',t.arraysize,'flags',int(t.creationFlags))
        draws=[]
        def walk(a):
            for c in a:
                if c.flags & rd.ActionFlags.Drawcall:
                    draws.append(c)
                if c.flags & (rd.ActionFlags.Clear):
                    P('clear event',c.eventId,c.GetName(ctrl.GetStructuredFile()))
                walk(c.children)
        walk(ctrl.GetRootActions())
        P('draws',len(draws))
        last={}; first={}
        for c in draws:
            ctrl.SetFrameEvent(c.eventId,True)
            outs=[o.resource for o in ctrl.GetPipelineState().GetOutputTargets() if o.resource!=rd.ResourceId.Null()]
            hit=[textures[o] for o in outs if o in textures and textures[o].width==128 and textures[o].height==128]
            if not hit: continue
            st=ctrl.GetVulkanPipelineState()
            vp=st.viewportScissor.viewportScissors[0]
            ro=ctrl.GetPipelineState().GetReadOnlyResources(rd.ShaderStage.Fragment)
            tb=[(textures[r.descriptor.resource].width,textures[r.descriptor.resource].height,textures[r.descriptor.resource].format.Name()) for r in ro if r.descriptor.resource in textures]
            bl=[(b.enabled,int(b.writeMask)) for b in st.colorBlend.blends]
            P('draw',c.eventId,'idx',c.numIndices,'out',int(outs[0]),'vp',vp.vp.x,vp.vp.y,vp.vp.width,vp.vp.height,'sc',vp.scissor.x,vp.scissor.y,vp.scissor.width,vp.scissor.height,'blend',bl,'tex',tb,'ztest',st.depthStencil.depthTestEnable,'zwrite',st.depthStencil.depthWriteEnable,'zfunc',st.depthStencil.depthFunction,'cull',st.rasterizer.cullMode)
            last[int(outs[0])]=c.eventId; first.setdefault(int(outs[0]),c.eventId)
        for rid,ev in first.items():
            ctrl.SetFrameEvent(ev,True)
            tex=[k for k in textures if int(k)==rid][0]
            open(OUT+'/atlas_first_%d.bin'%rid,'wb').write(ctrl.GetTextureData(tex,rd.Subresource(0,0,0)))
            P('saved first',rid,'after event',ev)
        for rid,ev in last.items():
            ctrl.SetFrameEvent(ev,True)
            sub=rd.Subresource(0,0,0)
            data=ctrl.GetTextureData(rd.ResourceId(rid) if False else [k for k in textures if int(k)==rid][0],sub)
            open(OUT+'/atlas_%d.bin'%rid,'wb').write(data)
            P('saved',rid,len(data),'after event',ev)
    except Exception as e:
        import traceback; P('ERR',traceback.format_exc())
    P('DONE')
pyrenderdoc.LoadCapture(os.environ['OAG_RDC'], rd.ReplayOptions(), os.environ['OAG_RDC'], False, False)
pyrenderdoc.Replay().BlockInvoke(work)
pyrenderdoc.Replay().BlockInvoke(lambda c: os._exit(0))
