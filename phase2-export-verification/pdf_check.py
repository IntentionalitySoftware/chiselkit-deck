import ctypes as c
from hashlib import sha256
from pathlib import Path
import csv,json,re,sys,math,io
from itertools import combinations
from PIL import Image,ImageChops,ImageDraw
import PIL,pypdf,pypdfium2 as pdf
from pypdfium2 import raw as r
from package_check import scene,U,out

assert __debug__ and (pypdf.__version__,PIL.__version__,str(pdf.PYPDFIUM_INFO))==("7.4.0","13.0.0","5.15.2")
assert str(pdf.PDFIUM_INFO).startswith("159.0.8149.0")
assert sys.version_info[:3]==(3,13,11)
for record in Path("locked.sha256").read_text().splitlines():
    digest,name=record.split()
    assert sha256(Path(name).read_bytes()).hexdigest()==digest
fontdata=Path("input/Roboto-Regular.ttf").read_bytes()
repeat=Path("tmp/replay")
layouts=["kpi","columns"]
png=Path("renders")
png.mkdir(exist_ok=True)

def read_text(page):
    text=page.get_textpage()
    rows=[]
    line=[]
    generated=[]
    for i in range(text.count_chars()):
        char=chr(r.FPDFText_GetUnicode(text,i))
        if r.FPDFText_IsGenerated(text,i):
            assert char in "\r\n "
            if char==" ":
                assert len(line)==1 and line[0][0]=="•","unanticipated synthetic space"
                generated.append(i)
            elif line:
                rows.append(line)
                line=[]
            continue
        x,y=c.c_double(),c.c_double()
        assert r.FPDFText_GetCharOrigin(text,i,x,y)
        face=r.FPDFTextObj_GetFont(r.FPDFText_GetTextObject(text,i))
        name=c.create_string_buffer(128)
        assert r.FPDFFont_GetBaseFontName(face,name,128) and name.value==b"Roboto-Regular"
        assert r.FPDFFont_GetIsEmbedded(face)==1
        size=r.FPDFText_GetFontSize(text,i)
        a,b,d,e=text.get_charbox(i)
        h=page.get_height()
        line.append((char,x.value,h-y.value,size,(a,h-e,d,h-b)))
    if line:rows.append(line)
    assert len(generated)==4
    return rows,text.get_text_range().splitlines()

def expected_lines(slots):
    for key,slot in slots.items():
        for j,row in enumerate(slot["lines"]):
            label=("• " if row["marker"] else "")+row["body"]["text"]
            yield key,j+1,label,row

def text_check(slots,observed,selected,parsed):
    strings=[e[2] for e in expected_lines(slots)]
    assert strings==selected==parsed,"text or wrap mismatch"
    assert [s.replace("• ","•") for s in strings]==["".join(z[0] for z in row) for row in observed],"Unicode mismatch"

def fonts(page,viewer):
    face,=[obj.get_object() for obj in page["/Resources"]["/Font"].get_object().values()]
    cmap=face["/ToUnicode"].get_data()
    assert b"beginbfchar" in cmap and b"2022" in cmap
    if viewer:
        assert face["/BaseFont"].endswith("+Roboto-Regular")
        desc=face["/FontDescriptor"]
        assert desc["/FontFile2"].get_data()
    else:
        assert face["/BaseFont"]=="/Roboto-Regular" and face["/Encoding"]=="/Identity-H"
        cid=face["/DescendantFonts"][0].get_object()
        assert cid["/CIDToGIDMap"]=="/Identity" and cid["/Subtype"]=="/CIDFontType2"
        assert cid["/FontDescriptor"]["/FontFile2"].get_data()==fontdata
        assert b"<072A> <00660069>" in cmap
    return face["/BaseFont"]

def raster(pg):
    w,h=[math.ceil(2*v) for v in pg.get_size()]
    bitmap=pdf.PdfBitmap.new_native(w,h,r.FPDFBitmap_BGR)
    bitmap.fill_rect((255,255,255,255),0,0,w,h)
    r.FPDF_RenderPageBitmapWithMatrix(bitmap,pg,r.FS_MATRIX(2,0,0,2,0,0),r.FS_RECTF(0,0,w,h),0)
    im=bitmap.to_pil().copy()
    assert im.mode=="RGB"
    return im

def mask(im):
    rr,gg,bb=im.split()
    return ImageChops.lighter(ImageChops.lighter(rr,gg),bb).point([0]+[255]*255)

def pxbox(box):
    l,t,r,b=[2*v/U for v in box]
    return math.floor(l)-1,math.floor(t)-1,math.ceil(r)+1,math.ceil(b)+1

def visible(im,slots):
    ink=mask(ImageChops.invert(im))
    draw=ImageDraw.Draw(ink)
    for slot in slots.values():
        box=pxbox(slot["rect"])
        assert ink.crop(box).getbbox()
        draw.rectangle((box[0],box[1],box[2]-1,box[3]-1),fill=0)
    assert ink.getbbox() is None,("stray or overflowing ink",ink.getbbox())

def compare_pixels(a,b,slots):
    assert a.size==(1920,1080) and b.size==(1921,1080)
    padded=Image.new("RGB",b.size,"white")
    padded.paste(a)
    diff=mask(ImageChops.difference(padded,b))
    per={k:diff.crop(pxbox(f["rect"])).histogram()[255] for k,f in slots.items()}
    assert sum(per.values())==diff.histogram()[255]
    return dict(total=sum(per.values()),bySlot=per)

def span(vals):
    return [round(min(vals),6),round(max(vals),6)]
def maxabs(vals):
    return round(max(map(abs,vals)),6)

def compare(slots,rows,viewer,direct,details):
    starts=[]
    alld=[]
    counts=0
    boxes=[]
    minclear=float("inf")
    for (key,j,label,row),actual,control in zip(expected_lines(slots),rows,direct,strict=True):
        l,t,right,b=[v/U for v in slots[key]["rect"]]
        pt=slots[key]["pt"]
        x0,y0,x1,y1=right,b,l,t
        idx=0
        for part in ("marker","body"):
            run=row[part]
            if not run: continue
            ds=[]
            for gid,ex,ey,ink in run["glyphs"]:
                char,x,y,size,box=actual[idx]
                _,refx,refy,*_=control[idx]
                if gid==1834:
                    assert char=="f" and actual[idx+1][0]=="i" and actual[idx+1][1:3]==(x,y)
                    idx+=1
                    counts+=1
                if ink is not None:
                    a,c,d,e=box
                    assert l<=a<d<=right and t<=c<e<=b,(key,box)
                    minclear=min(minclear,a-l,right-d,c-t,b-e)
                    x0,y0,x1,y1=min(x0,a),min(y0,c),max(x1,d),max(y1,e)
                ds.append((x-ex/U,y-ey/U,x-refx,y-refy,size-pt))
                idx+=1
            dx,dy,direct_x,direct_y,dsz=zip(*ds)
            if not viewer:
                assert max(map(abs,dx+dy))<=.01,"direct origin drift"
                assert max(map(abs,dsz))==0
            starts.append(ds[0])
            alld.extend(ds)
            details.append([key,j,part,run["text"],run["x"]/U,row["baseline"]/U,pt,*[round(v,6) for v in ds[0]],maxabs(dx),maxabs(dy),maxabs(direct_x),maxabs(direct_y)])
        assert idx==len(actual)
        boxes.append((x0,y0,x1,y1))
    for a,b in combinations(boxes,2):
        assert a[2]<=b[0] or b[2]<=a[0] or a[3]<=b[1] or b[3]<=a[1],"ink overlap"
    dx,dy,dxref,dyref,sz=zip(*starts)
    limit=1 if viewer else .01
    return dict(lines=len(rows),ligatures=counts,glyphs=len(alld),starts=len(starts),dx=span(dx),dy=span(dy),vsDirectX=span(dxref),vsDirectY=span(dyref),
        fontSizeDelta=span(sz),allGlyphMaxAbs=[maxabs(v) for v in list(zip(*alld))[:4]],minInkClearancePt=round(minclear,6),
        outsideGate=sum(any(abs(v)>limit for v in sample[:4]) for sample in starts))

def controls():
    data=(out/"edited.pdf").read_bytes()
    for old,new,why in [(b"<072A> <00660069>",b"<072A> <0066006A>","text or wrap mismatch"),
                        (b"52.000000 467.468740 Tm",b"57.000000 467.468740 Tm","direct origin drift")]:
        assert old in data
        mutated=data.replace(old,new,1)
        doc=pdf.PdfDocument(mutated)
        rows,selected=read_text(doc[0])
        slots=scene("edited",0)
        try:
            text_check(slots,rows,selected,pypdf.PdfReader(io.BytesIO(mutated),strict=True).pages[0].extract_text().splitlines())
            compare(slots,rows,False,rows,[])
        except AssertionError as err:assert why in str(err),err
        else:raise AssertionError("negative control not detected")
        yield why

def load(directory,name):
    path=directory/(name+".pdf")
    doc=pdf.PdfDocument(path)
    reader=pypdf.PdfReader(path,strict=True)
    assert len(doc)==len(reader.pages)==2
    if name.endswith("-impress"):
        assert reader.metadata["/Creator"]=="Impress" and reader.metadata["/Producer"].startswith("LibreOfficeDev 24.8.8.0.0 ")
    return doc,reader

def audit(version):
    result={}
    details=[["slot","line","part","text","sceneX","sceneY","scenePt","dx","dy","dxVsDirect","dyVsDirect","dPt","maxAbsDx","maxAbsDy","maxAbsDxVsDirect","maxAbsDyVsDirect"]]
    rows0={}
    imgs={}
    for viewer in (False,True):
        name=version+("-impress" if viewer else "")
        doc,reader=load(out,name)
        replay,replay_reader=load(repeat,name)
        group="impress" if viewer else "direct"
        result[group]={}
        if viewer:result["producer"]=reader.metadata["/Producer"]
        for i,layout in enumerate(layouts):
            slots=scene(version,i)
            pg=doc[i]
            page=reader.pages[i]
            repeat_pg=replay[i]
            rows,selected=read_text(pg)
            assert (rows,selected)==read_text(repeat_pg)
            text_check(slots,rows,selected,page.extract_text().splitlines())
            fontname=fonts(page,viewer)
            size=[float(page.mediabox.width),float(page.mediabox.height)]
            assert max(abs(a-b) for a,b in zip(size,[960,540]))<=(.05 if viewer else 0)
            if not viewer:rows0[i]=rows
            info=compare(slots,rows,viewer,rows0[i],details)
            info.update(page=size,font=fontname,readerInsertedBulletSpaces=4)
            im=raster(pg)
            assert ImageChops.difference(im,raster(repeat_pg)).getbbox() is None
            visible(im,slots)
            im.save(png/f"{version}-{layout}-{group}.png")
            info["rgbSha256"]=sha256(im.tobytes()).hexdigest()
            if not viewer:imgs[i]=im
            else:info["changedPixels"]=compare_pixels(imgs[i],im,slots)
            result[group][layout]=info
        with open(f"{version}-{group}.tsv","w") as file:
            csv.writer(file,delimiter="\t",lineterminator="\n").writerows(details)
        details=details[:1]
    return result

def resaved():
    doc,reader=load(out,"resaved-impress")
    orig,_=load(out,"edited-impress")
    again,_=load(repeat,"resaved-impress")
    for i in (0,1):
        old,labels=read_text(orig[i])
        rows,strings=read_text(doc[i])
        assert strings==[s.replace("$12.9M","$13.1M") for s in labels]==reader.pages[i].extract_text().splitlines()
        assert len(old)==len(rows)
        assert all(a==b for a,b,label in zip(old,rows,labels) if label!="$12.9M")
        im=raster(doc[i])
        assert ImageChops.difference(im,raster(again[i])).getbbox() is None
        delta=mask(ImageChops.difference(im,raster(orig[i])))
        if i==0:
            area=pxbox(scene("edited",i)["revenue/value"]["rect"])
            assert delta.histogram()[255]==delta.crop(area).histogram()[255]>0
            count=delta.histogram()[255]
        else:assert delta.getbbox() is None
    return dict(changedPixelsInsideRevenueValue=count,otherPixelsChanged=0)

if __name__=="__main__":
    result={name:audit(name) for name in ("before","edited")}
    result.update(controls=list(controls()),resaved=resaved())
    result["viewerPositionGate"]="FAIL" if any(result[v]["impress"][l]["outsideGate"] for v in ("before","edited") for l in layouts) else "PASS"
    print(json.dumps(result,indent=2))
