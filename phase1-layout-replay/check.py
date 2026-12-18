from copy import deepcopy
from hashlib import sha256
from itertools import combinations
from pathlib import Path
import json
from font import U, metrics, expect, width

assert __debug__, "Verification requires Python assertions"
fixtures=json.loads(Path("fixtures.json").read_text())["cases"]
trace=json.loads(Path("trace.json").read_text())
for line in Path("locked.sha256").read_text().splitlines():
    digest,file=line.split()
    assert sha256(Path(file).read_bytes()).hexdigest()==digest

def digest(obj):
    return sha256(json.dumps(obj,sort_keys=True,separators=(",",":"),ensure_ascii=False).encode()).hexdigest()

def inside(rect,box):
    l,t,r,b=rect
    a,c,d,e=box
    assert l<=a<d<=r and t<=c<e<=b, ("containment",rect,box)

def measure_run(run,pt,x,base,limits):
    computed=expect(run["text"],pt,x,base)
    assert run==computed, ("shape, advance or ink",run["text"])
    assert limits[0]<=x<x+run["advance"]<=limits[2]
    for gid,gx,gy,box in run["glyphs"]:
        if box is not None:
            inside(limits,box)

def validate(state,scene,allow_over=False):
    assert state["profile"]=="review-1"
    kpi=state["layout"]=="kpi"
    header="sales" if kpi else "launch"
    left,right=("revenue","pipeline") if kpi else ("pilot","national")
    assert set(scene)==set(state["text"])
    stacks={g:[] for g in (header,left,right)}
    order=next(test["state"]["text"] for test in fixtures if test["state"]["layout"]==state["layout"])
    assert set(order)==set(scene)
    for key in order:
        stacks[key.split("/")[0]].append(key)
    for a,b in combinations(scene,2):
        l,t,r,bottom=scene[a]["rect"]
        x,y,z,w=scene[b]["rect"]
        assert r<=x or z<=l or bottom<=y or w<=t, ("overlap",a,b)
    summary={"lines":0,"glyphs":0,"inkBoxes":0,"wrappedBullets":0}
    row_start=36*U
    for group in (header,left,right):
        top=row_start
        for key in stacks[group]:
            frame=scene[key]
            l,t,r,b=frame["rect"]
            assert all(type(v)==int for v in frame["rect"])
            assert t==top and l==(496 if group==right else 48)*U
            assert r==l+(864 if group==header else 416)*U
            if not allow_over:
                inside([48*U,36*U,912*U,504*U],frame["rect"])
            role=key.split("/")[1]
            bullet=role in ("won","next","open","first","second")
            pt={"value":40,"heading":24,"title":32,"summary":20 if kpi else 19}.get(role,18)
            assert frame["pt"]==pt
            asc,leading=metrics(pt)
            lines=frame["lines"]
            assert " ".join(line["body"]["text"] for line in lines)==state["text"][key], "lost text"
            summary["lines"]+=len(lines)
            summary["wrappedBullets"]+=int(bullet and len(lines)>1)
            if not kpi and role=="summary":
                assert len(lines)>1
            inner=[l+3*U,t+3*U,r-3*U,b-3*U]
            start=inner[0]+(24*U if bullet else 0)
            for j,line in enumerate(lines):
                y=inner[1]+leading*j
                inside(inner,line["bounds"])
                assert line["bounds"]==[start,y,inner[2],y+leading] and line["baseline"]==y+asc
                run=line["body"]
                measure_run(run,pt,start+U,y+asc,line["bounds"])
                if j+1<len(lines):
                    word=lines[j+1]["body"]["text"].split()[0]
                    merged=expect(run["text"]+" "+word,pt,start+U,y+asc)
                    assert start+U+width(merged)>inner[2], ("premature wrap",key)
                if bullet and j==0:
                    assert line["marker"]["text"]=="•"
                    measure_run(line["marker"],pt,l+4*U,y+asc,[inner[0],y,start-4*U,y+leading])
                else:
                    assert line["marker"] is None
                for segment in [run,line["marker"]]:
                    if segment:
                        summary["glyphs"]+=len(segment["glyphs"])
                        summary["inkBoxes"]+=sum(g[-1] is not None for g in segment["glyphs"])
            assert inner[3]==inner[1]+leading*len(lines)
            top=b+(18 if group==header else 10)*U
        if group==header:
            row_start=top
    assert summary["wrappedBullets"]>0
    summary["heightEmu"]=max(f["rect"][3] for f in scene.values())-36*U
    return summary

def patch(state,edits):
    result=deepcopy(state)
    for e in edits:
        assert e["key"] in result["text"]
        result["text"][e["key"]]=e["text"]
    return result

def verify_changes(pre,post):
    def view(o):
        return {k:{"frame":frame,"text":o["value"]["state"]["text"][k]} for k,frame in o["scene"].items()}
    a,b=view(pre),view(post)
    assert set(a)==set(b)
    changes=[{"key":k,"before":a[k],"after":b[k],"direct":a[k]["text"]!=b[k]["text"]} for k in sorted(a) if a[k]!=b[k]]
    assert post["value"]["changes"]==changes,"inexact delta"
    inverse=[{"key":c["key"],"text":c["before"]["text"]} for c in changes if c["direct"]]
    assert post["value"]["previous"]==inverse
    return {name:[c["key"] for c in changes if c["direct"]==flag] for name,flag in [("direct",True),("induced",False)]}

def verify_refusal(out,state,edits,axis,key):
    assert out["ok"] is False and out["code"]=="TextOverflow"
    assert set(out)=={"ok","code","details","message","proof"}
    attempted=patch(state,edits)
    if axis=="height":
        proof=out["proof"]
        required=validate(attempted,proof["scene"],True)["heightEmu"]
        assert key in proof["path"] and proof["scene"][proof["path"][-1]]["rect"][3]==required+36*U
        room=468*U
    else:
        word=attempted["text"][key].split()[-1]
        computed=expect(word,18,0,metrics(18)[0])
        assert out["proof"]==computed
        required=width(computed)
        room=(416-6-24-1)*U
    assert required>room
    assert out["details"]=={"key":key,"axis":axis,"availableEmu":room,"requiredEmu":required,"shortfallEmu":required-room}
    return out["details"]

def corruptions(base,commit,key):
    seen=[]
    for label,expected in [("clip last bullet","containment"),("overlap","overlap"),("omit induced change","inexact delta"),("drop word","lost text"),("alter ink","shape, advance or ink")]:
        bad=deepcopy(commit)
        frame=bad["scene"][key]
        run=frame["lines"][-1]["body"]
        if label=="clip last bullet": frame["rect"][3]-=6*U
        if label=="overlap": frame["rect"][1]-=15*U
        if label=="omit induced change":
            changes=bad["value"]["changes"]
            changes.remove(next(c for c in changes if not c["direct"]))
        if label=="drop word": run["text"]=run["text"].split(" ",1)[-1]
        if label=="alter ink": run["glyphs"][0][3][2]+=1
        try:
            validate(bad["value"]["state"],bad["scene"])
            verify_changes(base,bad)
        except AssertionError as e:
            assert expected in str(e), (label,e)
            seen.append(label)
        else:
            raise AssertionError(label+" not detected")
    return seen

def check(test,steps):
    state=test["state"]
    kpi=state["layout"]=="kpi"
    assert [s["name"] for s in steps]==["base","preview","commit","prefix","over","wide","head","undo"]
    assert [s["tx"] for s in steps]==[0,0,1,1,1,1,1,2]
    base,preview,commit,prefix,over,wide,head,undo=[s["out"] for s in steps]
    assert [s["edits"] for s in steps]==[[],test["fit"],test["fit"],test["over"][:1],test["over"],test["wide"],[],commit["value"]["previous"]]
    assert preview==commit
    changed=patch(state,test["fit"])
    assert patch(changed,steps[-1]["edits"])==state
    assert digest(state)!=digest(changed)
    prefix_state=patch(changed,test["over"][:1])
    for out,target in [(base,state),(commit,changed),(head,changed),(undo,state),(prefix,prefix_state)]:
        assert out["ok"] and out["value"]["state"]==target and out["digest"]==digest(target)
    validate(prefix_state,prefix["scene"])
    assert verify_changes(commit,prefix)["direct"]==[test["over"][0]["key"]]
    assert head["scene"]==commit["scene"] and undo["scene"]==base["scene"]
    assert verify_changes(base,base)==verify_changes(commit,head)=={"direct":[],"induced":[]}
    delta=verify_changes(base,commit)
    assert verify_changes(commit,undo)==delta
    key="sales/summary" if kpi else "pilot/first"
    result={"before":validate(state,base["scene"]),"after":validate(changed,commit["scene"]),"changes":delta,
        "stateDigests":[o["digest"] for o in [base,commit,undo]],"sceneDigests":[digest(o["scene"]) for o in [base,commit,undo]],
        "tx":[s["tx"] for s in steps],"lineCounts":[len(o["scene"][key]["lines"]) for o in [base,commit]]}
    assert result["lineCounts"][0]==1 and result["lineCounts"][1]>1
    shifts={k:f["rect"][1]-base["scene"][k]["rect"][1] for k,f in commit["scene"].items()}
    result["shiftEmu"]={k:d for k,d in shifts.items() if d}
    assert set(result["shiftEmu"])==({k for k in shifts if not k.startswith("sales/")} if kpi else {"pilot/second"})
    assert set(result["shiftEmu"].values())=={commit["scene"][key]["rect"][3]-base["scene"][key]["rect"][3]}
    assert all(d>0 for d in result["shiftEmu"].values())
    assert set(delta["induced"])==set(result["shiftEmu"])-set(delta["direct"])
    result["over"]=verify_refusal(over,changed,test["over"],"height",key)
    result["wide"]=verify_refusal(wide,changed,test["wide"],"width","pipeline/next" if kpi else key)
    result["detected"]=corruptions(base,commit,"pipeline/next" if kpi else "pilot/second")
    return result

assert len(trace)==len(fixtures)==2
summary={f["state"]["layout"]:check(f,t) for f,t in zip(fixtures,trace)}
hashes=json.loads(Path("parity.json").read_text())
assert set(hashes)=={"native","wasm","native-repeat","wasm-repeat"}
expected=[]
for steps in trace:
    for step in steps:
        expected.append(digest(step["out"]))
        if step["name"] in ("commit","over","wide","undo"):
            expected.append(expected[-1])
assert len(expected)==24 and all(run==expected for run in hashes.values())
summary["identicalResponsesPerPass"]=len(expected)
summary["traceSha256"]=sha256(Path("trace.json").read_bytes()).hexdigest()
print(json.dumps(summary,indent=2))
