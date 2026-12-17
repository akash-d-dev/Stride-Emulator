"""Offline evidence report. Accept one session directory, never read outside it."""
from pathlib import Path
from bisect import bisect_left
import csv
import json
import math
import statistics
import sys
from html import escape
from incidents import compare_contacts, panels, present_times


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8-sig")) if path.is_file() else {}


def cell(v):
    if isinstance(v, float):
        return f"{v:,.2f}"
    return escape(str(v))


def table(header, rows):
    if not rows:
        return '<p class="quiet">Unavailable in this capture.</p>'
    body = "".join("<tr>" + "".join(f"<td>{cell(c)}</td>" for c in row) + "</tr>" for row in rows)
    return '<div class="scroll"><table><thead><tr>' + "".join(f"<th>{escape(h)}</th>" for h in header) + "</tr></thead><tbody>" + body + "</tbody></table></div>"


def metric(title, value, unit=""):
    return f'<div class="metric"><label>{escape(title)}</label><strong>{cell(value)} <small>{escape(unit)}</small></strong></div>'


def timeline(d, selected, delivery):
    if not (d/"frames.csv").exists():
        return ""
    # Peak within each 0.5 s bin to keep single-frame stalls visible.
    bins = {}
    with (d/"frames.csv").open(encoding="utf-8-sig",newline="") as f:
        for r in csv.DictReader(f):
            r = {k.lower(): v for k,v in r.items() if k}
            if " / ".join(r[k] for k in ("application","processid","swapchainaddress","runtime") if k in r) != selected:
                continue
            if r.get("dropped") in ("0","1"):
                delivery["flagged_samples"]=delivery.get("flagged_samples",0)+1
                delivery["dropped"]=delivery.get("dropped",0)+int(r["dropped"])
            try:
                t = int(float(r["timeinseconds"]) * 2)
                ms = float(r["msbetweenpresents"])
            except (KeyError,ValueError,TypeError,OverflowError):
                continue
            if ms > 0 and math.isfinite(ms):
                bins[t] = max(bins.get(t, 0), ms)
    if not bins:
        return ""
    end = max(bins)+1
    w=1000/end
    bars=[]
    for t,ms in bins.items():
        height=min(160,ms*1.6)
        color="#e79242" if ms>50 else "#168779"
        bars.append(f'<rect x="{w*t:.2f}" y="{160-height:.2f}" width="{max(.1,w*.85):.2f}" height="{height:.2f}" fill="{color}"><title>{t/2:.1f}s · {ms:.2f} ms</title></rect>')
    return '<h2>Peak interval every half second</h2><svg viewBox="0 0 1000 162">'+''.join(bars)+'</svg><p>0 to %.1f seconds. Orange exceeds 50 ms. Bars are clipped at 100 ms. Hover for the measured value.</p>'%(end/2)


def resources(d,name="resources.csv"):
    rows=[]
    if (d/name).exists():
        with (d/name).open(encoding="utf-8-sig") as f:
            for r in csv.DictReader(f):
                rows.append([float(r[k]) for k in ("epoch_ms","cpu_total_ms","working_bytes","private_bytes")] + [float(r["gpu_3d_pct"]) if r["gpu_3d_pct"] else None])
    if len(rows)<2:
        return [], {}
    span=(rows[-1][0]-rows[0][0])/1000
    data=[]
    details={"span_s":span}
    for i,name,scale in ((2,"Working set · MiB",2**20),(3,"Private commit · MiB",2**20),(4,"3D engine load · %",1)):
        a=[r[i]/scale for r in rows if r[i] is not None]
        if not a:
            continue
        n=max(1,len(a)//10)
        data.append((name,len(a),statistics.median(a[:n]),statistics.median(a),statistics.median(a[-n:]),max(a)))
        details[name]=dict(first=statistics.median(a[:n]),last=statistics.median(a[-n:]),peak=max(a))
    if span>0:
        details["avg_cpu_cores"]=(rows[-1][1]-rows[0][1])/1000/span
    return data, details


def touch_samples(line):
    if "StrideLab: samples," in line:
        for row in line.split("samples,",1)[1].strip().split("|"):
            values=row.split(",")
            if len(values)==11:
                yield values
    elif "StrideLab: touch," in line:
        values=line.split("touch,",1)[1].strip().split(",")
        if len(values)==9:
            yield values+["0",""]


def guest(d):
    anchors=[]
    if (d/"clock.csv").exists():
        for line in (d/"clock.csv").read_text().splitlines():
            host,up,error=map(float,line.split(","))
            anchors.append((up*1000,host-up*1000,error))
    result={}
    if not (d/"lab.txt").exists():
        return result
    n=span=peak=touches=slow=over50=over100=history=missing=0
    previous=None
    first=anchors[0][0] if anchors else 0
    gaps=[]
    with (d/"lab.txt").open(errors="replace") as f:
        for line in f:
            if "StrideLab: frames," in line:
                values=line.split("frames,")[-1].split(",")
                if len(values)<8:
                    continue
                end,frames,ns,worst,x,y,z,_=map(int,values[:8])
                # logcat -T 1 may include pre-session history. Count only full blocks.
                if (end-ns)/1e6 < first:
                    continue
                if len(values)>8 and len(values[8:])==frames:
                    gaps.extend(float(v) for v in values[8:])
                n+=frames
                span+=ns
                peak=max(peak,worst)
                slow+=x
                over50+=y
                over100+=z
            for row in touch_samples(line):
                if int(row[0])>=first:
                    touches+=1
                    history+=int(row[9])
                    if row[10]:
                        seq=int(row[10])
                        if previous is not None and seq>previous+1:
                            missing+=seq-previous-1
                        previous=seq
    result.update(frames=n,reported_seconds=span/1e9,draw_fps=n*1e9/span if span else None,
                  max_gap_ms=peak/1e6,over25=slow,over50=over50,over100=over100,pointer_rows=touches,
                  historical_rows=history,missing_rows=missing if previous is not None else None)
    if n and len(gaps)==n:
        gaps.sort(reverse=True)
        result.update(draw_low1=1000/statistics.mean(gaps[:math.ceil(n/100)]),
                      draw_low01=1000/statistics.mean(gaps[:math.ceil(n/1000)]))
    if anchors:
        result.update(clock_samples=len(anchors),median_uncertainty_ms=statistics.median(a[2] for a in anchors))
        with (d/"guest-events.csv").open("w",newline="") as out, (d/"lab.txt").open(errors="replace") as f:
            w=csv.writer(out)
            w.writerow(("epoch_ms_estimate","anchor_uncertainty_ms","distance_to_anchor_ms","uptime_ms","action","pointer","life","x","y","history","camera_x","camera_y","historical","sequence"))
            for line in f:
                for vals in touch_samples(line):
                    t=int(vals[0])
                    if t<first:
                        continue
                    up,offset,error=min(anchors,key=lambda a:abs(t-a[0]))
                    w.writerow((t+offset,error,abs(t-up),*vals))
    return result


def game_memory(d):
    if not (d/"guest-memory.csv").is_file():
        return {}
    with (d/"guest-memory.csv").open(encoding="utf-8-sig") as f:
        rows=list(csv.DictReader(f))
    if not rows:
        return {}
    result={"samples":len(rows)}
    for key in ("rss","virtual","available","swapfree"):
        values=[int(r[key+"_kib"])/1024 for r in rows]
        result[key+"_mib"]=dict(first=values[0],last=values[-1],peak=max(values),minimum=min(values))
    return result


def contact_summary(d,drag_fire=False):
    if not (d/"context.csv").exists():
        return {}
    starts={}
    interrupted={"main":0,"scope":0}
    camera_up=None
    handoffs={"total":0,"main_held":0,"scope_held":0,"both_held":0}
    lock_failures=visible_cursor=0
    complete=bad=dx=dy=left_ends=0
    short_look=0
    mid=None
    if (d/"profile.toml").exists():
        for line in (d/"profile.toml").read_text(encoding="utf-8-sig").splitlines():
            field,_,value=line.partition("=")
            if field.strip()=="width" and value.strip().isdigit():
                mid=int(value)/2
    with (d/"context.csv").open(encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            key=r["life"]
            if r["kind"]=="down":
                if r["slot"]=="0" and camera_up and r.get("seq")==camera_up:
                    held={s.get("action") for s in starts.values()}
                    handoffs["total"]+=1
                    handoffs["main_held"]+=int("4" in held)
                    handoffs["scope_held"]+=int("6" in held)
                    handoffs["both_held"]+=int({"4","6"} <= held)
                camera_up=None
                if r["slot"]=="0":
                    r["during_fire"]=any(s.get("action")=="4" for s in starts.values())
                starts[key]=r
            if r["kind"]=="release":
                camera_up=None
            if r["kind"] in ("mouse_capture_failed","mouse_capture_lost"):
                lock_failures+=1
            if r["kind"]=="cursor_visible":
                visible_cursor+=1
            if r["kind"] in ("focus_loss","mouse_capture_lost"):
                for start in starts.values():
                    button={"4":"main","6":"scope"}.get(start.get("action"))
                    if button and 0 <= int(r["us"])-int(start["us"]) <= 10_000:
                        interrupted[button]+=1
            if r["kind"]=="up":
                start=starts.pop(key,None)
                if not start or start["slot"]!=r["slot"]:
                    bad+=1
                    continue
                complete+=1
                if r["slot"]=="0":
                    if start["during_fire"] and r.get("us") and start.get("us"):
                        short_look+=int(0 <= int(r["us"])-int(start["us"]) < 16_667)
                    left_ends+=int(mid is not None and int(r["x"])<mid)
                    camera_up=r.get("seq")
                if r["slot"]=="0" or (drag_fire and start.get("action")=="4"):
                    dx+=int(r["x"])-int(start["x"])
                    dy+=int(r["y"])-int(start["y"])
    return dict(short_look_during_fire=short_look,paired=complete,unmatched=len(starts)+bad,net_x=dx,net_y=dy,
                interrupted_presses=interrupted,mouse_capture_failures=lock_failures,
                visible_cursor_samples=visible_cursor,mapped_handoffs=handoffs,
                look_ends_on_left=left_ends if mid is not None else None)


def captured_frames(d, stream, summary):
    """Only include complete host intervals inside a mouse capture period."""
    if not summary or not stream or not (d/"context.csv").exists():
        return {}
    spans=[]
    restarts=[]
    camera_up=None
    start=None
    with (d/"context.csv").open(encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            if r.get("slot")=="0" and r["kind"]=="up":
                camera_up=r.get("seq")
            if r["kind"]=="down":
                if camera_up and r.get("slot")=="0" and r.get("seq")==camera_up:
                    restarts.append(int(r["us"]))
                camera_up=None
            if r["kind"]=="capture":
                camera_up=None
                start=int(r["us"])
            elif r["kind"]=="release" and start is not None:
                spans.append((start,int(r["us"])))
                start=None
    if not spans:
        return {}
    pos=0
    gaps=[]
    alignment={key:dict(intervals=0,over33=0) for key in ("near","other")}
    for t,ms in present_times(d,stream,summary["epoch_us"]):
        while pos<len(spans) and spans[pos][1]<t:
            pos+=1
        if pos==len(spans):
            break
        if t-ms*1000>=spans[pos][0]:
            gaps.append(ms)
            i=bisect_left(restarts,t-25_000)
            near=i<len(restarts) and restarts[i]<=t+25_000
            bucket=alignment["near" if near else "other"]
            bucket["intervals"]+=1
            bucket["over33"]+=int(ms>33)
    if not gaps:
        return {}
    gaps.sort(reverse=True)
    n=len(gaps)
    return dict(restart_alignment=alignment,intervals=n,avg_fps=1000/statistics.mean(gaps),low1=1000/statistics.mean(gaps[:math.ceil(n/100)]),
                low01=1000/statistics.mean(gaps[:math.ceil(n/1000)]),worst_ms=gaps[0],over50=sum(ms>50 for ms in gaps))


def generate(d):
    frames=read_json(d/"frames.json")
    surface=read_json(d/"guest-frames.json")
    info=read_json(d/"session.json")
    summary=read_json(d/"summary.json")
    rss,resources_info=resources(d)
    controller,controller_info=resources(d,"controller.csv")
    lab=guest(d)
    series=sorted(frames.items(),key=lambda item:-item[1]["samples"])
    primary=[(key,s) for key,s in series if key.lower().endswith(" / msbetweenpresents")]
    cards=plot=""
    rows=[]
    observed=[]
    hypotheses=[]
    delivery={}
    captured={}
    memory=game_memory(d)
    if memory:
        observed.append("Across {samples} samples, game RSS went from {rss_mib[first]:.0f} to {rss_mib[last]:.0f} MiB and peaked at {rss_mib[peak]:.0f} MiB. Guest available memory reached a minimum of {available_mib[minimum]:.0f} MiB. Virtual address space and swap samples are in the evidence file.".format(**memory))
    elif (d/"guest-memory.csv").exists():
        observed.append("No valid guest memory samples were available.")
    exits=(d/"game-exit.txt").read_text(encoding="utf-8-sig").splitlines() if (d/"game-exit.txt").is_file() else []
    observed.extend("Android exit record · "+line for line in exits)
    if primary:
        key,s=primary[0]
        cards="".join(metric(k,s[v],u) for k,v,u in [("Host average","avg_fps","FPS"),("1% low","low1","FPS"),("0.1% low","low01","FPS"),("Worst interval","max_ms","ms")])
        prefix=key.rsplit(" / ",1)[0]
        captured=captured_frames(d,prefix,summary)
        if captured:
            observed.append("While the mouse was captured, host presents averaged {avg_fps:.2f} FPS. Lows were {low1:.2f} and {low01:.2f}. The worst interval was {worst_ms:.2f} ms and {over50} exceeded 50 ms.".format(**captured))
            alignment=captured["restart_alignment"]
            if alignment["near"]["intervals"]:
                observed.append("Of the host intervals ending within 25 ms either side of a LOOK restart, {near[over33]} of {near[intervals]} exceeded 33 ms. Elsewhere, {other[over33]} of {other[intervals]} exceeded 33 ms. Timing overlap alone cannot establish cause.".format(**alignment))
        plot=timeline(d,prefix,delivery)
        displayed=next((v for k,v in series if k.lower()==prefix.lower()+" / msbetweendisplaychange"),None)
        if displayed:
            delivery["display_changes_per_s"]=displayed["avg_fps"]
            cards+=metric("Host display changes",displayed["avg_fps"],"/s")
        if delivery.get("flagged_samples"):
            observed.append("PresentMon flagged {dropped} of {flagged_samples} presents as dropped in the selected host stream.".format(**delivery))
            if delivery["dropped"]/delivery["flagged_samples"]>.01:
                hypotheses.append("Compare host display changes with Android surface presentations. Check window visibility and composition before assuming Android missed frames.")
        observed.append("The busiest presentation stream recorded %d intervals over 50 ms and %d over 100 ms."%tuple(s["over_ms_16_67_25_33_33_50_100"][-2:]))
        if s["max_ms"]>50:
            hypotheses.append("Compare stalls with guest draw gaps, CPU use and memory trends. These samples cannot assign a cause to a single stall.")
    if lab:
        if not cards:
            cards=metric("Draw rate",lab["draw_fps"],"FPS")+metric("Draw frames",lab["frames"])+metric("Worst draw gap",lab["max_gap_ms"],"ms")+metric("Gaps >50 ms",lab["over50"])
        observed.append("Lab reported %.1f seconds of draw callbacks and %d pointer rows. A callback is not a displayed image."%(lab["reported_seconds"],lab["pointer_rows"]))
    if surface:
        if surface.get("intervals"):
            observed.append("Android layer {package} recorded {presents_per_s:.2f} presentations/s over {observed_s:.2f} seconds. The 1% and 0.1% lows were {low1:.2f} and {low01:.2f}.".format(**surface))
        if surface.get("segments")!=1 or surface.get("buffer_gaps") or surface.get("query_errors") or surface.get("missing_samples") or not surface.get("intervals"):
            hypotheses.append("Guest presentation coverage is incomplete. Check layer changes and collection gaps before comparing frame rates.")
    elif (d/"surface-errors.txt").exists():
        observed.append("Requested Android presentation sampling was unavailable.")
    contacts=contact_summary(d,summary.get("drag_fire",False))
    comparison=compare_contacts(d,summary)
    if comparison:
        contacts.update(comparison)
        if comparison["host_handoffs"]:
            observed.append("Android camera displacement was available across {checked_handoffs} of {host_handoffs} swipe handoffs.".format(**comparison))
            jump=comparison["max_handoff_jump_px"]
            if jump is not None:
                observed.append("Largest change in accumulated lab displacement between lifting and restarting the camera touch was %.3f px."%jump)
                if jump>0:
                    hypotheses.append("Inspect the old camera UP and next DOWN for a displacement change. Check touch pairing and missing samples around the boundary.")
        observed.append("Matched {matched_lifetimes} full Android lifetimes by start position and estimated time. Unpaired host starts {unpaired_host}, extra Android starts {extra_guest_starts}, button drift samples {button_drift_rows}, endpoint errors over 2 px {endpoint_errors_over_2px}.".format(**comparison))
        if any(comparison[k] for k in ("cancellations","button_drift_rows","endpoint_errors_over_2px","unpaired_host")):
            hypotheses.append("Check Android cancellations, incomplete trace boundaries, clock uncertainty and input queue depth. Pairing uses a 2 px start tolerance and a 250 ms delivery window plus clock uncertainty.")
    if contacts:
        if contacts.get("look_ends_on_left"):
            observed.append("Stride ended %d LOOK swipes in the left half. Check for interference with a floating joystick."%contacts["look_ends_on_left"])
        if contacts.get("mapped_handoffs"):
            observed.append("Stride mapped {total} camera swipe restarts, including {main_held} with MAIN held, {scope_held} with SCOPE held and {both_held} with both held. Counts overlap.".format(**contacts["mapped_handoffs"]))
        if not lab and summary:
            observed.append("Only host input is observable here. The game does not report received touch positions or aim response to Stride.")
        if contacts.get("visible_cursor_samples"):
            observed.append("Windows reported a visible cursor in %d capture checks."%contacts["visible_cursor_samples"])
        if contacts.get("mouse_capture_failures"):
            observed.append("Windows mouse capture failed or ended unexpectedly %d time(s)."%contacts["mouse_capture_failures"])
        interrupted=contacts.get("interrupted_presses",{})
        if any(interrupted.values()):
            observed.append("Stride lost focus or mouse capture within 10 ms of a held button press. MAIN {main}, SCOPE {scope}.".format(**interrupted))
            hypotheses.append("Check for clicks reaching the window beneath the capture surface. Compare button releases and Android focus before changing the layout.")
        observed.append("Mapped contact lifetimes: {paired} paired, {unmatched} unmatched. Net mapped camera movement: ({net_x}, {net_y}) px.".format(**contacts))
    if summary:
        if "left_aim_samples" in summary:
            observed.append("Stride placed {left_aim_samples} LOOK or MAIN samples in the left half of the display.".format(**summary))
            if summary.get("drag_fire"):
                observed.append("Drag fire sent {main_drag_moves} MAIN moves. LOOK started {overflow_look_starts} times to carry motion beyond the drag area.".format(**summary))
                if "main_moves_from_handoff" in summary:
                    observed.append("MAIN moved {main_moves_from_handoff} times from the first LOOK packet through fire release, summed over all holds.".format(**summary))
                    if summary["main_moves_from_handoff"]:
                        hypotheses.append("Check for competing fire and camera movements within a single hold.")
                if contacts:
                    observed.append("{short_look_during_fire} LOOK contacts that began during firing lasted under 16.67 ms.".format(**contacts))
        if "stream_dequeues" in summary:
            observed.append("Transport dequeued {stream_dequeues} of {mapped_changes} mapped changes. Queue p99 {p99_queue_us_capped_at_5000} µs (capped at 5000), peak {max_queue_us} µs. Rejected batches {rejected_batches}. Dequeue does not confirm Android delivery.".format(**summary))
            if summary["mapped_changes"]!=summary["stream_dequeues"]:
                hypotheses.append("Check stream disconnects, rejected batches and recorder drops before comparing contact paths.")
        observed.append("Mapper p99: %s μs (capped at 5000). Raw packets: %d. Errors: %d. Dropped diagnostic rows: %d. Early evictions: %d."%(summary["p99_mapper_us_capped_at_5000"],summary["mouse_packets"],summary["observed_errors"],summary["recorder_drops"],summary["early_evictions"]))
        if summary.get("rejected_batches") or summary["recorder_drops"]:
            hypotheses.append("Check input queue saturation and connection state before interpreting any apparent movement loss.")
        observed.append("F8 markers at "+(", ".join("%.3f s"%(v/1e6) for v in summary["markers_us"]) or "no recorded times")+".")
        if summary.get("focus_tail_us") is not None:
            observed.append("Stride saved a partial input trace when it could no longer confirm game focus. This alone does not establish a crash.")
    for key,s in series:
        rows.append((key,s["samples"],s["excluded"],s["avg_fps"],s["low1"],s["low01"],s["p99_ms"],s["p999_ms"],s["max_ms"]))
    if resources_info:
        observed.append("Target process sampled for %.1f seconds, averaging %.2f logical CPU cores."%(resources_info["span_s"],resources_info.get("avg_cpu_cores",0)))
    charts,incidents=panels(d,summary,primary[0][0].rsplit(" / ",1)[0] if primary else None)
    if any(x["mismatch"] for x in incidents):
        hypotheses.append("Check the marked packets for missing movement, incomplete history or a change in fractional rounding.")
    if lab.get("missing_rows"):
        hypotheses.append("The Android trace has sequence gaps. Check log throughput before drawing conclusions about input loss.")
    meta=info.get("settings","")
    title=info.get("scene",d.name)
    detail="".join(f"<li>{escape(s)}</li>" for s in observed)
    html="""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Stride · Session report</title>
<style>
body{background:#f3f6f7;color:#152635;font:16px/1.5 'Segoe UI',sans-serif;margin:4% auto;padding:0 3%;max-width:1240px}
header{color:#08766e;letter-spacing:3px;font-weight:700}h1{margin:12px 0 8px;font-size:36px}h2{margin:26px 0 12px;font-size:20px}
p,.quiet{color:#4e6272}section{display:grid;grid-template-columns:repeat(auto-fit,minmax(190px,1fr));gap:12px}
.metric,article,.scroll{background:white;border:1px solid #dde6e8;border-radius:12px;padding:16px}
label{display:block;font-weight:500;color:#476573}strong{font-size:30px}small{font-size:15px;color:#168779}
svg{width:100%;background:#fff;display:block}table{border-collapse:collapse;width:100%;white-space:nowrap;font-size:14px}
th,td{text-align:right;padding:9px;border-bottom:1px solid #e6eef0}th:first-child,td:first-child{text-align:left}
.scroll{overflow:auto}li{margin:.4em 0}pre{white-space:pre-wrap}article{margin-top:20px}
</style><header>STRIDE &nbsp; / &nbsp; SESSION REPORT</header>"""
    html+=f"<h1>{escape(title)}</h1><p>{escape(meta)}</p><section>{cards}</section>{plot}"
    html+=f"<h2>Observed</h2><article><ul>{detail}</ul></article>"
    html+=charts
    html+="<h2>Host streams</h2>"+table(["Process / PID / surface / runtime / metric","Valid","Skipped","Avg FPS","1% low","0.1% low","P99 ms","P99.9 ms","Max ms"],rows)
    html+="<p>Headline FPS uses the busiest msBetweenPresents stream. Verify the gameplay surface before comparing results. Lows use the mean of the slowest 1% and 0.1% of valid intervals, rounded up to whole samples.</p>"
    html+="<h2>Target process</h2>"+table(["Metric","Samples","First 10% median","Median","Last 10% median","Peak"],rss)
    if controller:
        html+="<h2>Stride controller</h2>"+table(["Metric","Samples","First 10% median","Median","Last 10% median","Peak"],controller)
        html+=f"<p>Average CPU use in logical cores was {cell(controller_info.get('avg_cpu_cores'))}.</p>"
    if lab:
        html+="<h2>Lab counters</h2>"+table(["Measurement","Value"],lab.items())
    if surface:
        html+="<h2>Android surface presentations</h2>"+table(["Measurement","Value"],surface.items())
    html+="<h2>Next checks</h2><p>"+escape(" ".join(hypotheses) or "Use matched workloads and compare individual streams.")+"</p>"
    html+="<p>Unavailable here: game camera angles, internal aim state, unique rendered frames and input-to-display latency. Guest clock anchors use half the ADB round trip plus 10 ms of uptime resolution. Suspend or clock changes can invalidate alignment.</p></html>"
    (d/"report.html").write_text(html,encoding="utf-8")
    (d/"evidence.json").write_text(json.dumps(dict(game_memory=memory,game_exits=exits,guest=lab,surface=surface,delivery=delivery,captured_host=captured,process=resources_info,controller=controller_info,contacts=contacts,incidents=incidents,observed=observed,hypotheses=hypotheses),indent=2))


if __name__=="__main__":
    generate(Path(sys.argv[1]))

