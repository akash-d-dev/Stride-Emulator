"""Summarize Linux protocol B events. An ID is unique only until its contact ends."""
import re
import sys
import json
from pathlib import Path

EVENT=re.compile(r"\[\s*([\d.]+)\]\s+EV_(?:ABS|SYN)\s+(\S+)\s+(\S+)")

def analyze(lines):
    slot=0
    active={}
    last={}
    history=[]
    partial=unknown=outside=samples=concurrent=drops=0
    invalid=False
    for line in lines:
        match=EVENT.search(line)
        if not match:
            continue
        ts,code,value=match.groups()
        t=float(ts)
        v=int(value,16)
        if v>=2**31:
            v-=2**32
        if code=="SYN_DROPPED":
            drops+=1
            invalid=True
            active.clear()
            last.clear()
        if invalid:
            if code=="SYN_REPORT":
                invalid=False
            continue
        if code=="ABS_MT_SLOT":
            slot=v
        elif code=="ABS_MT_TRACKING_ID":
            if slot in active:
                active.pop(slot)["end"]=t
            elif v<0:
                partial+=1
            if v>=0:
                rec={"sequence":len(history)+1,"slot":slot,"id":v,"start":t,"end":None}
                history.append(rec)
                active[slot]=rec
        elif code in ("ABS_MT_POSITION_X","ABS_MT_POSITION_Y"):
            # The kernel can suppress unchanged axis values across contact IDs.
            last.setdefault(slot,{})[code[-1]]=v
        elif code=="SYN_REPORT":
            concurrent=max(concurrent,len(active))
            for s in active:
                xy=last.get(s,{})
                if len(xy)<2:
                    unknown+=1
                    continue
                samples+=1
                outside+=int(any(not 0<=x<=32767 for x in xy.values()))
    return dict(starts=len(history),distinct_slot_id_pairs=len({(r["slot"],r["id"]) for r in history}),
                complete=sum(r["end"] is not None for r in history),unmatched_end=partial,
                unfinished=sum(r["end"] is None for r in history),max_simultaneous=concurrent,
                unknown_positions=unknown,known_positions=samples,outside_0_32767=outside,
                discontinuities=drops,assumptions="Initial slot 0. Incomplete lifetimes at a trace edge do not imply stuck touches.")

if __name__=="__main__":
    with Path(sys.argv[1]).open(encoding="utf-8-sig") as f:
        print(json.dumps(analyze(f),indent=2))

