import glob
JS = """<script>document.addEventListener('DOMContentLoaded',()=>{document.querySelectorAll('pre.term').forEach(pre=>{
const w=document.createTreeWalker(pre,NodeFilter.SHOW_TEXT);const nodes=[];while(w.nextNode())nodes.push(w.currentNode);
nodes.forEach(t=>{if(t.parentElement.classList.contains('cw'))return;const s=t.nodeValue;
const off=c=>{const o=c.codePointAt(0);return o>=0x250&&!(o>=0x2500&&o<=0x259F);};
if(![...s].some(off))return;const f=document.createDocumentFragment();let buf='';
for(const ch of s){if(off(ch)){if(buf){f.appendChild(document.createTextNode(buf));buf='';}
const i=document.createElement('i');i.className='cw';i.textContent=ch;f.appendChild(i);}else buf+=ch;}
if(buf)f.appendChild(document.createTextNode(buf));t.parentNode.replaceChild(f,t);});});});</script>"""
for f in glob.glob('pages/*.html')+glob.glob('pagesc/*.html'):
    t=open(f).read()
    if 'createTreeWalker' in t: continue
    open(f,'w').write(t.replace('</body>',JS+'</body>',1))
