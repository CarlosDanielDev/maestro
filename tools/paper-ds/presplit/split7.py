import re,html,json,os
from pathlib import Path
import argparse
C='┏┓┗┛╭╮╰╯╔╗╚╝┌┐└┘┳┻┣┫╋'
FONT='font-family:var(--font-term);font-size:13.33px;line-height:16px;letter-spacing:-0.0019em;'
pat=re.compile(r'<div style="width:(\d+)px;([^"]*)">([^<]*)</div>')
def esc(s): return html.escape(s,quote=False).replace("'","&#x27;")
def mk(font):
    def rep(m):
        w,st,raw=int(m.group(1)),m.group(2),m.group(3)
        t=html.unescape(raw)
        f=FONT if font else ''
        if not (re.search('['+C+']',t) or '━━━' in t) or len(t)<2:
            return f'<div style="width:{w}px;{f}{st}">{raw}</div>' if font else m.group(0)
        segs=[];cur=''
        for ch in t:
            if ch in C:
                if cur: segs.append(cur);cur=''
                segs.append(ch)
            else: cur+=ch
        if cur: segs.append(cur)
        # further split ━ runs
        s2=[]
        for s in segs:
            s2+= [x for x in re.split(r'(━{3,})',s) if x]
        extra=w-len(t)*8
        st2=st if 'white-space:pre' in st else st+';white-space:pre'
        out=[]
        for i,s in enumerate(s2):
            sw=len(s)*8+(extra if i==len(s2)-1 else 0)
            if s.startswith('━━━'):
                out.append(f'<div layer-name="Clip" style="width:{sw}px;flex-shrink:0;overflow:hidden;display:flex"><div style="width:{sw+16}px;{f}{st2}">{s}</div></div>')
            else:
                out.append(f'<div style="width:{sw}px;{f}{st2}">{esc(s)}</div>')
        return ''.join(out)
    return rep
ap=argparse.ArgumentParser(description='Split box-drawing runs in compose-out parts into 8px cells and add --font-term on Panel parts (Paper glyph fix).')
ap.add_argument('mids',nargs='+',metavar='MID',help='mock ids to process (compose-out/<mid>/)')
ap.add_argument('--root',default=str(Path(__file__).resolve().parent.parent/'compose-out'),help='compose-out dir (default: the compose-out/ next to this script folder)')
args=ap.parse_args()
root=args.root
for mid in args.mids:
    man=json.load(open(f'{root}/{mid}/manifest.json'))
    os.makedirs(mid,exist_ok=True)
    for p in man['parts']:
        s=open(f'{root}/{mid}/{p["file"]}').read()
        pp=p['parent_path'] or []
        font=bool(pp) and pp[-1].startswith('Panel')
        n=s if p['file']=='part-00.html' else pat.sub(mk(font),s)
        open(f'{mid}/{p["file"]}','w').write(n)
        print(mid,p['file'],len(s),'->',len(n),'font' if font else '')
