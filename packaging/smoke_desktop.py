#!/usr/bin/env python3
"""Install real shell payload, launch via desktop entry, play and uninstall in target/."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import shutil
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from distribute import ROOT, WORK, APP_ID, fresh, version

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('media',type=Path)
args=parser.parse_args()
base=fresh(WORK/'desktop-smoke')
media=base/('Media file $ Price %'+args.media.suffix)
shutil.copy2(args.media,media)
prefix=base/'User Space $ Price %'
env=os.environ.copy();env.pop('LD_LIBRARY_PATH',None)
for key in ['XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_CACHE_HOME','MESA_SHADER_CACHE_DIR']:
    path=base/key;path.mkdir();env[key]=str(path)
env['TMPDIR']=str(base)
results=[]
def check(label,command):
    log=base/f'{len(results):02d}.log'
    with log.open('w') as output:
        result=subprocess.run(list(map(str,command)),env=env,cwd=ROOT,stdout=output,stderr=subprocess.STDOUT,timeout=70)
    results.append({'test':label,'exit_code':result.returncode,'log':log.name})
    (base/'results.json').write_text(json.dumps({'scope':'real shell install/desktop launch/playback/uninstall into isolated prefix; no host package-manager changes','checks':results},indent=2)+'\n')
    if result.returncode: raise RuntimeError(f'{label} failed: {log}')
assets=WORK/'artifacts'
check('standalone shell install',['sh',assets/'rlc-install.sh','--archive',assets/f'rlc-{version()}-linux-x86_64.tar.gz','--checksums',assets/'SHA256SUMS','--prefix',prefix])
entry=prefix/'share/applications'/f'{APP_ID}.desktop'
check('installed desktop syntax',['desktop-file-validate',entry])
check('installed runtime version',[prefix/'bin/rlc','--version'])
check('installed media probe',[prefix/'bin/rlc','info',media])
check('installed media playback to EOF',[prefix/'bin/rlc','play',media,'--exit-at-eof'])
check('desktop launcher without file',[sys.executable,ROOT/'packaging/gui_smoke.py','--desktop-entry',entry,'--output',base/'empty-window.log'])
check('desktop Open With media path',[sys.executable,ROOT/'packaging/gui_smoke.py','--desktop-entry',entry,'--media',media,'--output',base/'media-window.log'])
check('desktop Open With missing file stays open',[sys.executable,ROOT/'packaging/gui_smoke.py','--desktop-entry',entry,'--media',base/'missing.mp4','--output',base/'missing-window.log'])
check('desktop Open With missing playlist stays open',[sys.executable,ROOT/'packaging/gui_smoke.py','--desktop-entry',entry,'--media',base/'missing.m3u','--output',base/'missing-playlist-window.log'])
cache=(prefix/'share/applications/mimeinfo.cache').read_text()
assert 'video/mp4=' in cache and APP_ID+'.desktop' in cache
sentinel=prefix/'keep.txt';sentinel.write_text('unowned data')
check('shell uninstall',[prefix/'bin/rlc-uninstall'])
assert not (prefix/'bin/rlc').exists() and not entry.exists() and sentinel.read_text()=='unowned data'
assert APP_ID+'.desktop' not in (prefix/'share/applications/mimeinfo.cache').read_text()
print(json.dumps({'passed':len(results),'results':str(base/'results.json')}))
