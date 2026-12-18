"""macOS-only diagnostic. Slide glyph IDs and origins are from the evaluated scene."""
from ctypes import CDLL, Structure, c_double, c_size_t, c_void_p, c_uint, c_ushort, c_char_p, POINTER, create_string_buffer
from pathlib import Path
import json, struct, zlib
from font import expect, U

cg=CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
ptr,real,size=c_void_p,c_double,c_size_t

class Point(Structure):
    _fields_=[("x", real),("y",real)]

class Rect(Structure):
    _fields_=[(name,real) for name in ("x","y","w","h")]

def bind(name,ret,*args):
    f=getattr(cg,name)
    f.argtypes=args
    f.restype=ret
    return f

scale=1.5
W,H=1040,1352
w,h=int(W*scale),int(H*scale)
pixels=create_string_buffer(w*h*4)
space=bind("CGColorSpaceCreateDeviceRGB",ptr)()
ctx=bind("CGBitmapContextCreate",ptr,ptr,size,size,size,size,ptr,c_uint)(pixels,w,h,8,4*w,space,1)
provider=bind("CGDataProviderCreateWithFilename",ptr,c_char_p)(b"Roboto-Regular.ttf")
face=bind("CGFontCreateWithDataProvider",ptr,ptr)(provider)
assert ctx and face
bind("CGContextSetFont",None,ptr,ptr)(ctx,face)
bind("CGContextScaleCTM",None,ptr,real,real)(ctx,scale,scale)
fill=bind("CGContextSetRGBFillColor",None,ptr,real,real,real,real)
set_size=bind("CGContextSetFontSize",None,ptr,real)
fill_rect=bind("CGContextFillRect",None,ptr,Rect)
show=bind("CGContextShowGlyphsAtPositions",None,ptr,POINTER(c_ushort),POINTER(Point),size)

def color(hexcode):
    fill(ctx,*(n/255 for n in bytes.fromhex(hexcode)),1)

def rect(x,y,width,height,c):
    color(c)
    fill_rect(ctx,Rect(x,H-y-height,width,height))

def draw(glyphs,x,y,pt,c):
    color(c)
    set_size(ctx,pt)
    ids=(c_ushort*len(glyphs))(*(g[0] for g in glyphs))
    positions=(Point*len(glyphs))(*(Point(x+gx/U,H-y-gy/U) for _,gx,gy,_ in glyphs))
    show(ctx,ids,positions,len(glyphs))

def label(text,x,y,pt,c):
    draw(expect(text,pt,0,0)["glyphs"],x,y,pt,c)

def save(name):
    def chunk(tag,b):
        return struct.pack(">I",len(b))+tag+b+struct.pack(">I",zlib.crc32(tag+b))
    raw=pixels.raw
    assert raw[3::4]==b"\xff"*(w*h)
    data=b"".join(b"\0"+raw[y*4*w:(y+1)*4*w] for y in range(h))
    out=b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",w,h,8,6,0,0,0))+chunk(b"IDAT",zlib.compress(data,8))+chunk(b"IEND",b"")
    Path(name+".png").write_bytes(out)

navy,white,teal,amber="112A3C","FFFFFF","0D7068","93430E"
muted,pale,accent="BDD4DF","E5F5F0","FFD190"
trace=json.loads(Path("trace.json").read_text())
evidence=json.loads(Path("evidence.json").read_text())
for index,(case,steps) in enumerate(zip(("kpi","columns"),trace)):
    before,after=steps[0]["out"],steps[2]["out"]
    e=evidence[case]
    dy=next(iter(e["shiftEmu"].values()))/U
    target="revenue/label" if index==0 else "pilot/second"
    start=before["scene"][target]["rect"][1]/U
    n,m=e["lineCounts"]
    title="KPI review" if index==0 else "Two-column comparison"
    change="Summary" if index==0 else "First pilot bullet"
    effect="Both KPI columns" if index==0 else "Second pilot bullet"
    rect(0,0,W,H,navy)
    label(f"0{index+1}   /   {title}",40,43,28,white)
    label("FIT DIAGNOSTIC    /    Not a viewer screenshot",650,40,16,muted)
    label("BEFORE    /    tx 0",40,88,18,muted)
    label("AFTER    /    tx 1",40,691,18,muted)
    label(f"{change}: {n} to {m} lines",310,691,18,accent)
    label(f"{effect}: {dy:g} pt lower",615,691,18,"95E2CD")
    for edited,scene,y in [(False,before["scene"],105),(True,after["scene"],708)]:
        x=40
        rect(x,y,960,540,white)
        for k,f in scene.items():
            l,t,r,b=[v/U for v in f["rect"]]
            direct=k in e["changes"]["direct"]
            induced=k in e["changes"]["induced"]
            if edited and (direct or induced):
                rect(x+l,y+t,r-l,b-t,"FFF1DF" if direct else pale)
                rect(x+l-3,y+t,3,b-t,amber if direct else teal)
            elif direct or induced:
                rect(x+l,y+t,r-l,b-t,"F3F6F8")
            ink=navy if f["pt"]>=24 else "294456"
            if edited and direct:
                ink=amber
            for row in f["lines"]:
                for run in (row["body"],row["marker"]):
                    if run:
                        draw(run["glyphs"],x,y,f["pt"],ink)
        if edited:
            rect(x+21,y+start,2,dy,teal)
            for cy in (start,start+dy):
                rect(x+21,y+cy,14,2,teal)
    label("Edited copy",62,1293,17,white)
    rect(40,1279,13,13,accent)
    label("Moved only",225,1293,17,white)
    rect(203,1279,13,13,"95E2CD")
    label("Bracket: old and new top edges",375,1293,17,muted)
    label("960 x 540 pt   /   Roboto Regular",745,1293,17,muted)
    label("Resolved glyph positions, with frame highlights added for comparison.",40,1325,16,muted)
    save(case)
