"""Loopback SRT contribution, SRT output and one deliberately broken output."""
import os, secrets, subprocess as sp, tempfile, time, urllib.request, json
from pathlib import Path
root=Path(__file__).resolve().parents[1]
key=secrets.token_hex(24)
def api(cmd=None):
    req=urllib.request.Request('http://127.0.0.1:8787/api/'+('control/'+cmd if cmd else 'status'),
        headers={'Authorization':'Bearer '+key,'Content-Type':'application/json'},
        data=b'{"generation":0}' if cmd else None)
    return json.load(urllib.request.urlopen(req,timeout=3))
with tempfile.TemporaryDirectory() as d:
    cfg=json.loads((root/'config.example.json').read_text())
    cfg.update(simulation=False,direct_srt=True,delay=1)
    cfg['profiles']=cfg['profiles'][:1]
    Path(d,'config.json').write_text(json.dumps(cfg))
    source='srt://127.0.0.1:19711'
    out='srt://127.0.0.1:19712'
    children=[]
    def spawn(args,**kw):
        child=sp.Popen(args,cwd=d,**kw)
        children.append(child)
        return child
    try:
        sink=spawn(['ffmpeg','-loglevel','error','-i',out+'?mode=listener','-t','14','-map','0','-c','copy','received.ts'])
        server=spawn([root/'target/debug'/('uestreamhub.exe' if os.name=='nt' else 'uestreamhub')],env={**{k:v for k,v in os.environ.items() if not k.startswith(('TWITCH_','YT_','HUB_'))},'HUB_OWNER':key,'HUB_SRT_URL':source+'?mode=listener','TWITCH_URL':out+'?mode=caller&pkt_size=1316','YOUTUBE_URL':'rtmp://127.0.0.1:19715/live/test'})
        time.sleep(2)
        assert not api()['simulation']
        api('start')
        time.sleep(1)
        sender=spawn(['ffmpeg','-loglevel','error','-re','-f','lavfi','-i','testsrc2=s=640x360:r=30','-f','lavfi','-i','sine=frequency=700:sample_rate=48000','-c:v','libx264','-preset','ultrafast','-g','30','-c:a','aac','-t','25','-f','mpegts',source+'?mode=caller&pkt_size=1316'])
        modes=set()
        for i in range(24):
            stats=api()['stats']
            modes.add(stats['profile-wide']['mode'])
            if sink.poll() is not None:break
            time.sleep(1)
        print(modes,stats)
        assert sink.wait(timeout=4)==0 and {'program','backup'}<=modes
        sp.run(['ffmpeg','-loglevel','error','-xerror','-i',str(Path(d,'received.ts')),'-f','null','-'],check=True)
        assert stats['YOUTUBE_URL']['reconnects']>0
        api('stop')
    finally:
        for c in children[::-1]:
            if c.poll() is None:c.terminate()
            c.wait()
