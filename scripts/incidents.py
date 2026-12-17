"""Bounded interval summaries for local F8 reports. No game-state inference."""
import csv
import json
import math
from pathlib import Path

STEP = 20_000


def compare_contacts(d,summary):
    """Pair observed lab fingers with intended contacts by position and start time."""
    if not summary or not (d/"guest-events.csv").is_file() or not (d/"context.csv").is_file():
        return {}
    host=[]
    lifetimes={}
    previous_up=None
    handoffs=[]
    with (d/"context.csv").open(encoding="utf-8-sig",newline="") as f:
        for r in csv.DictReader(f):
            key=(r["slot"],r["life"])
            if r["kind"]=="down":
                if r["slot"]=="0" and previous_up and previous_up[0]==r.get("seq"):
                    handoffs.append((previous_up[1],r))
                previous_up=None
                lifetimes[key]=r
                host.append(r)
            if r["kind"]=="up" and key in lifetimes:
                start=lifetimes.pop(key)
                start["end"]=(int(r["x"]),int(r["y"]))
                if r["slot"]=="0" and r.get("seq"):
                    previous_up=(r["seq"],start)
            if r["kind"]=="release":
                previous_up=None
    active={}
    pairs=extra=cancels=drift=bad=next_host=0
    endpoint=None
    with (d/"guest-events.csv").open(newline="") as f:
        for r in csv.DictReader(f):
            key=(r["pointer"],r["life"])
            xy=(float(r["x"]),float(r["y"]))
            if r["action"] in ("0","5"):
                t=float(r["epoch_ms_estimate"])-summary["epoch_us"]/1000
                uncertainty=float(r["anchor_uncertainty_ms"])
                while next_host<len(host) and t-int(host[next_host]["us"])/1000>250+uncertainty:
                    next_host+=1
                for i in range(next_host,len(host)):
                    candidate=host[i]
                    if int(candidate["us"])/1000-t>uncertainty:
                        break
                    if "guest" not in candidate and math.dist(xy,(int(candidate["x"]),int(candidate["y"])))<=2:
                        candidate["guest"]=key
                        if candidate["slot"]=="0" and r.get("camera_x") and r.get("camera_y"):
                            candidate["camera_start"]=(float(r["camera_x"]),float(r["camera_y"]))
                        active[key]=(candidate,xy)
                        break
                if key not in active:
                    extra+=1
            if key not in active:
                continue
            start,origin=active[key]
            if (start["action"]=="6" or (start["action"]=="4" and not summary.get("drag_fire"))) and math.dist(origin,xy)>1:
                drift+=1
            if r["action"] in ("1","3","6"):
                active.pop(key)
                if r["action"]=="3":
                    cancels+=1
                elif "end" in start:
                    if start["slot"]=="0" and r.get("camera_x") and r.get("camera_y"):
                        start["camera_end"]=(float(r["camera_x"]),float(r["camera_y"]))
                    error=math.dist(start["end"],xy)
                    endpoint=max(endpoint or 0,error)
                    bad+=int(error>2)
                    pairs+=1
    jumps=[math.dist(a["camera_end"],b["camera_start"]) for a,b in handoffs
           if "camera_end" in a and "camera_start" in b]
    return dict(matched_lifetimes=pairs,unpaired_host=len(host)-pairs,extra_guest_starts=extra,
                host_handoffs=len(handoffs),checked_handoffs=len(jumps),
                max_handoff_jump_px=max(jumps,default=None),
                cancellations=cancels,button_drift_rows=drift,endpoint_errors_over_2px=bad,
                max_endpoint_error_px=endpoint)


def present_times(d, stream, epoch):
    clock = d/"present-clock.json"
    if not stream or not clock.exists() or not (d/"frames.csv").is_file():
        return
    anchor = json.loads(clock.read_text(encoding="utf-8-sig"))
    with (d/"frames.csv").open(encoding="utf-8-sig", newline="") as f:
        for record in csv.DictReader(f):
            row = {k.lower(): v for k,v in record.items() if k}
            if " / ".join(row[k] for k in ("application","processid","swapchainaddress","runtime") if k in row) != stream:
                continue
            try:
                qpc = int(row.get("qpctime") or row.get("cpustartqpc") or "")
                ms = float(row["msbetweenpresents"])
            except (TypeError,KeyError,ValueError):
                continue
            if math.isfinite(ms) and ms>0:
                yield int((qpc-anchor["ticks"])*1e6/anchor["frequency"] + anchor["epoch_ms"]*1000-epoch), ms


def incident(d, at, summary, stream):
    start = max(0,at-30_000_000)
    end = min(summary["duration_us"],at+10_000_000)
    gain = summary.get("gain")
    bins = [[0]*13 for _ in range((end-start)//STEP+1)]
    last = {}
    issues = 0
    residual = None
    expected = None
    packet = None
    raw_count = 0
    comparable = 0
    last_us = None
    longest_gap = 0
    active = {}
    lifted=None
    # Recover the active slots at a truncated marker boundary from the context log.
    if (d/"context.csv").exists():
        with (d/"context.csv").open(newline="") as f:
            for row in csv.DictReader(f):
                if int(row["us"]) >= start:
                    break
                if row["kind"]=="down":
                    active[row["slot"]]=int(row["action"])
                if row["kind"]=="up":
                    active.pop(row["slot"],None)
    pos = 0
    with (d/f"marker-{at}.csv").open(newline="") as f:
        for row in csv.DictReader(f):
            t = int(row["us"])
            if not start<=t<=end:
                continue
            index = (t-start)//STEP
            b = bins[index]
            while pos < index:
                bins[pos][8:12]=[int(action in active.values()) for action in (0,1,4,6)]
                pos+=1
            kind = row["kind"]
            seq = row.get("seq")
            slot = row["slot"]
            if kind == "dequeue":
                b[6]=max(b[6],int(row["queue_us"]))
                continue
            if kind == "raw":
                if expected is not None:
                    comparable+=1
                    issues+=int(any(abs(v)>1e-5 for v in expected))
                packet=seq
                raw_count+=1
                if last_us is not None:
                    longest_gap=max(longest_gap,t-last_us)
                last_us=t
                counts = [int(row[k]) for k in ("dx","dy")]
                new = [float(row[k]) for k in ("rx","ry")]
                expected=None
                scale=summary["fire_gain"] if summary.get("drag_fire") and row.get("action")=="4" else gain
                if scale:
                    if residual is not None and seq:
                        expected=[counts[k]*scale[k]+residual[k]-new[k] for k in range(2)]
                    for k in range(2):
                        b[k]+=counts[k]*scale[k]
                residual=new
                b[4]+=1
                b[5]=max(b[5],int(row["queued"]))
            elif kind in ("release","capture"):
                if expected is not None:
                    comparable+=1
                    issues+=int(any(abs(v)>1e-5 for v in expected))
                expected=None
                residual=[0.,0.]
                last_us=None
                last.clear()
                active.clear()
            elif kind in ("down","move","up"):
                key=(slot,row["life"])
                xy=(int(row["x"]),int(row["y"]))
                if kind=="down":
                    active[slot]=int(row["action"])
                    if slot=="0" and packet and seq==packet and seq==lifted:
                        b[12]+=1
                if kind=="move" and (slot=="0" or (summary.get("drag_fire") and row.get("action")=="4")):
                    if key in last:
                        for k in range(2):
                            delta=xy[k]-last[key][k]
                            b[2+k]+=delta
                            if expected is not None and seq==packet:
                                expected[k]-=delta
                    else:
                        expected=None
                if kind=="up":
                    if slot=="0":
                        lifted=seq
                    active.pop(slot,None)
                    last.pop(key,None)
                else:
                    last[key]=xy
    if expected is not None:
        comparable+=1
        issues+=int(any(abs(v)>1e-5 for v in expected))
    while pos < len(bins):
        bins[pos][8:12]=[int(action in active.values()) for action in (0,1,4,6)]
        pos+=1
    frames=0
    for t,ms in present_times(d,stream,summary["epoch_us"]):
        if start<=t<=end:
            frames+=1
            b=bins[(t-start)//STEP]
            b[7]=max(b[7],ms)
    info=dict(marker_us=at,packets=raw_count,compared=comparable,mismatch=issues,
              longest_packet_gap_us=longest_gap,aligned_host_frames=frames,
              truncated=start!=at-30_000_000 or end!=at+10_000_000 or
              bool(summary.get("recorder_drops") or summary.get("early_evictions")))
    return info,dict(offset=(start-at)/1000,step=STEP/1000,
                     values=[[round(x,4) for x in b[:13]] for b in bins])


def panels(d,summary,stream):
    html=""
    results=[]
    focus=summary.get("focus_tail_us")
    markers=summary.get("markers_us",[])
    for marker in markers+([focus] if focus is not None else []):
        label="Focus check failed" if marker==focus else "F8 incident"
        at=int(marker)
        if not (d/f"marker-{at}.csv").exists() or not summary.get("gain"):
            continue
        info,plot=incident(d,at,summary,stream)
        info["trigger"]="focus_check_failed" if marker==focus else "F8"
        results.append(info)
        coverage="Partial trace" if info["truncated"] else "Full marker window"
        frames="Host frame timing unavailable." if not info["aligned_host_frames"] else "Host times use a performance-counter anchor."
        html+=f"""<h2>{label} at {at/1e6:.3f} s</h2><article><b>{coverage}</b> · {info['packets']} packets ·
        {info['mismatch']} displacement mismatches in {info['compared']} comparable packets.
        <p>Move over the chart to inspect a 20 ms interval. Teal shows scaled mouse motion and orange shows combined LOOK and MAIN movement.
        The red line marks the event. {frames} Empty intervals can include pauses in physical movement.</p>
        <canvas style="width:100%;height:auto" width="1120" height="395"></canvas><output></output>
        <script type="application/json">{json.dumps(plot,allow_nan=False,separators=(',',':'))}</script></article>"""
    if results:
        html+="<script>"+Path(__file__).with_name("incident-chart.js").read_text(encoding="utf-8")+"</script>"
    return html,results
