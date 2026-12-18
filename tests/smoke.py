"""Run after cargo build. No platform keys, network destinations or real cameras."""
import json, os, secrets, subprocess, tempfile, time, urllib.request, urllib.error
from pathlib import Path
root = Path(__file__).resolve().parents[1]
exe = root / 'target/debug' / ('uestreamhub.exe' if os.name == 'nt' else 'uestreamhub')
key = secrets.token_hex(24)
base = 'http://127.0.0.1:8787/api/'
def call(route='status', body=None):
    req = urllib.request.Request(base + route, headers={'Authorization':'Bearer '+key,'Content-Type':'application/json'},
                                 data=json.dumps(body).encode() if body is not None else None)
    with urllib.request.urlopen(req,timeout=4) as res:
        return res.read() if route.startswith('preview') else json.load(res)
def act(a):
    return call('control/'+a,call()['state'])
def wait(mode):
    for _ in range(50):
        s=call()
        if all(s['stats'].get('profile-'+n,{}).get('mode')==mode for n in ('wide','portrait')):
            print(mode,s['stats']['profile-wide'],flush=True)
            return
        time.sleep(.25)
    raise AssertionError(s)
with tempfile.TemporaryDirectory() as d:
    cfg=json.loads((root/'config.example.json').read_text())
    cfg['delay']=2
    Path(d,'config.json').write_text(json.dumps(cfg))
    p=subprocess.Popen([exe],cwd=d,env={**os.environ,'HUB_OWNER':key})
    try:
        for i in range(50):
            try:
                if call()['simulation']: break
            except OSError: time.sleep(.2)
        assert not call()['state']['armed']
        act('start')
        wait('program')
        assert call('preview/image')[:2]==b'\xff\xd8'
        assert call('preview/audio')[:4]==b'RIFF'
        act('outage')
        wait('backup')
        act('restore')
        wait('program')
        act('dump')
        wait('privacy')
        try: call('preview/image')
        except urllib.error.HTTPError as e: assert e.code==404
        else: raise AssertionError('privacy bypass')
        time.sleep(3)
        act('stop')
        wait('idle')
        for n in ('wide','portrait'):
            f=max(Path(d,'runtime').glob('test-'+n+'-*.ts'),key=lambda f:f.stat().st_size)
            data=subprocess.check_output(['ffprobe','-v','error','-show_entries','stream=codec_name','-of','json',f])
            assert {s['codec_name'] for s in json.loads(data)['streams']}=={'aac','h264'}
            subprocess.run(['ffmpeg','-v','error','-xerror','-i',f,'-f','null','-'],check=True)
    finally:
        p.terminate()
        p.wait()
