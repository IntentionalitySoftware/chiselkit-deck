"""Independent, pinned Roboto Roman subset only. No installed fonts or shaping library."""
from functools import cache
from hashlib import sha256
from pathlib import Path
from struct import unpack_from, iter_unpack

U = 12700
font = Path("Roboto-Regular.ttf").read_bytes()
assert sha256(font).hexdigest() == "56a45233d29f11b4dfb86d248e921939d115778f87325e7ae8cc108383d6664d"
assert sha256(Path("FONT-LICENSE").read_bytes()).hexdigest() == "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4"

def u(p):
    return unpack_from(">H", font, p)[0]

def i(p):
    return unpack_from(">h", font, p)[0]

def big(p):
    return unpack_from(">I", font, p)[0]

tables = {tag.decode(): offset for tag, _, offset, _ in iter_unpack(">4sIII",font[12:12+16*u(4)])}
em = u(tables["head"]+18)
asc, desc, gap = unpack_from(">hhh", font, tables["hhea"]+4)
assert (em,asc,desc,gap) == (2048,2146,-555,0)
assert u(tables["OS/2"]+8) == 0 and i(tables["head"]+50) == 1
cmap = tables["cmap"]
fmt12 = next(cmap+big(p+4) for p in range(cmap+4,cmap+4+8*u(cmap+2),8) if u(cmap+big(p+4))==12)
points = {}
for p in range(fmt12+16,fmt12+16+12*big(fmt12+12),12):
    start,end,gid = unpack_from(">III",font,p)
    for cp in range(start,end+1):
        points[chr(cp)] = gid+cp-start

def lookup(table,index):
    t=tables[table]
    base=t+u(t+8)
    pos=base+u(base+2+2*index)
    assert u(pos)=={"GSUB":4,"GPOS":2}[table]
    return [pos+u(pos+6+2*j) for j in range(u(pos+4))]

def coverage(p):
    if u(p)==1:
        return {u(p+4+j*2):j for j in range(u(p+2))}
    assert u(p)==2
    return {gid:n+gid-a for a,b,n in iter_unpack(">HHH",font[p+4:p+4+6*u(p+2)]) for gid in range(a,b+1)}

def classes(p):
    if u(p)==1:
        return {u(p+2)+j:u(p+6+2*j) for j in range(u(p+4))}
    assert u(p)==2
    return {gid:n for a,b,n in iter_unpack(">HHH",font[p+4:p+4+6*u(p+2)]) for gid in range(a,b+1)}

ligatures=[]
for index in (14,15):
    for p in lookup("GSUB",index):
        assert u(p)==1
        rules={}
        for gid,j in coverage(p+u(p+2)).items():
            q=p+u(p+6+j*2)
            rules[gid]=[]
            for k in range(u(q)):
                v=q+u(q+2+2*k)
                rules[gid].append(([gid]+[u(v+4+2*z) for z in range(u(v+2)-1)],u(v)))
        ligatures.append(rules)

def shape(s):
    ids=[points[c] for c in s]
    for table in ligatures:
        j=0
        while j<len(ids):
            for seq,gid in table.get(ids[j],[]):
                if ids[j:j+len(seq)]==seq:
                    ids[j:j+len(seq)]=[gid]
                    break
            j+=1
    assert min(ids)>0
    return ids

pairs={}
for p in lookup("GPOS",13):
    assert (u(p+4),u(p+6))==(4,0)
    covered=coverage(p+u(p+2))
    if u(p)==1:
        for gid,j in covered.items():
            q=p+u(p+10+j*2)
            for k in range(u(q)):
                pairs.setdefault((gid,u(q+2+k*4)), i(q+4+k*4))
    else:
        assert u(p)==2
        class_left, class_right = classes(p+u(p+8)), classes(p+u(p+10))
        grid=p+16
        stride=u(p+14)
        indexed=set(covered)

@cache
def kerning(a,b):
    if (a,b) in pairs:
        return pairs[a,b]
    if a in indexed:
        return i(grid+2*(class_left.get(a,0)*stride+class_right.get(b,0)))
    return 0

@cache
def box(gid):
    q=tables["loca"]+4*gid
    if big(q)==big(q+4):
        return None
    return unpack_from(">hhhh",font,tables["glyf"]+big(q)+2)

def metrics(pt):
    to_emu=lambda n: -((-n*pt*U)//em)
    height=to_emu(asc)+to_emu(gap-desc)
    return to_emu(asc), -(-height//(U//4))*(U//4)

def expect(text,pt,x,base):
    ids=shape(text)
    scale=pt*U
    glyphs=[]
    pen=0
    for gid,after in zip(ids,ids[1:]+[0]):
        gx=x+(pen*scale+em//2)//em
        ink=None
        if box(gid):
            l,b,r,t=box(gid)
            ink=[gx+l*scale//em,base+(-t*scale)//em,gx-((-r*scale)//em),base-(b*scale//em)]
        glyphs.append([gid,gx,base,ink])
        pen+=u(tables["hmtx"]+min(gid,u(tables["hhea"]+34)-1)*4)+kerning(gid,after)
    return {"text":text,"x":x,"advance":-((-pen*scale)//em),"glyphs":glyphs}

def width(run):
    return max([run["advance"]]+[box[2]-run["x"] for *_,box in run["glyphs"] if box])
