"""Offline evidence report. Accept one session directory, never read outside it."""
from pathlib import Path
import csv
import json
import math
import statistics
import sys
from html import escape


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


def timeline(d, selected):
    if not (d/"frames.csv").exists():
        return ""
    # Peak within each 0.5 s bin to keep single-frame stalls visible.
    bins = {}
    with (d/"frames.csv").open(encoding="utf-8-sig",newline="") as f:
        for r in csv.DictReader(f):
            r = {k.lower(): v for k,v in r.items() if k}
            if " / ".join(r[k] for k in ("application","processid","swapchainaddress","runtime") if k in r) != selected:
                continue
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


def resources(d):
    rows=[]
    if (d/"resources.csv").exists():
        with (d/"resources.csv").open(encoding="utf-8-sig") as f:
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


def guest(d):
    anchors=[]
    if (d/"clock.csv").exists():
        for line in (d/"clock.csv").read_text().splitlines():
            host,up,error=map(float,line.split(","))
            anchors.append((up*1000,host-up*1000,error))
    result={}
    if not (d/"lab.txt").exists():
        return result
    n=span=peak=touches=slow=over50=over100=0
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
            if "StrideLab: touch," in line:
                if int(line.split("touch,")[-1].split(",")[0])>=first:
                    touches+=1
    result.update(frames=n,reported_seconds=span/1e9,draw_fps=n*1e9/span if span else None,
                  max_gap_ms=peak/1e6,over25=slow,over50=over50,over100=over100,pointer_rows=touches)
    if n and len(gaps)==n:
        gaps.sort(reverse=True)
        result.update(draw_low1=1000/statistics.mean(gaps[:math.ceil(n/100)]),
                      draw_low01=1000/statistics.mean(gaps[:math.ceil(n/1000)]))
    if anchors:
        result.update(clock_samples=len(anchors),median_uncertainty_ms=statistics.median(a[2] for a in anchors))
        with (d/"guest-events.csv").open("w",newline="") as out, (d/"lab.txt").open(errors="replace") as f:
            w=csv.writer(out)
            w.writerow(("epoch_ms_estimate","anchor_uncertainty_ms","distance_to_anchor_ms","uptime_ms","action","pointer","life","x","y","history","camera_x","camera_y"))
            for line in f:
                if "StrideLab: touch," not in line:
                    continue
                vals=line.split("touch,")[-1].strip().split(",")
                if len(vals)!=9:
                    continue
                t=int(vals[0])
                if t<first:
                    continue
                up,offset,error=min(anchors,key=lambda a:abs(t-a[0]))
                w.writerow((t+offset,error,abs(t-up),*vals))
    return result


def contact_summary(d):
    if not (d/"context.csv").exists():
        return {}
    starts={}
    complete=bad=dx=dy=0
    with (d/"context.csv").open(encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            key=r["life"]
            if r["kind"]=="down":
                starts[key]=r
            if r["kind"]=="up":
                start=starts.pop(key,None)
                if not start or start["slot"]!=r["slot"]:
                    bad+=1
                    continue
                complete+=1
                if r["slot"]=="0":
                    dx+=int(r["x"])-int(start["x"])
                    dy+=int(r["y"])-int(start["y"])
    return dict(paired=complete,unmatched=len(starts)+bad,net_x=dx,net_y=dy)


def generate(d):
    frames=read_json(d/"frames.json")
    info=read_json(d/"session.json")
    summary=read_json(d/"summary.json")
    rss,resources_info=resources(d)
    lab=guest(d)
    series=sorted(frames.items(),key=lambda item:-item[1]["samples"])
    primary=[(key,s) for key,s in series if key.lower().endswith(" / msbetweenpresents")]
    cards=plot=""
    rows=[]
    observed=[]
    hypotheses=[]
    if primary:
        key,s=primary[0]
        cards="".join(metric(k,s[v],u) for k,v,u in [("Host average","avg_fps","FPS"),("1% low","low1","FPS"),("0.1% low","low01","FPS"),("Worst interval","max_ms","ms")])
        plot=timeline(d,key.rsplit(" / ",1)[0])
        observed.append("The busiest presentation stream recorded %d intervals over 50 ms and %d over 100 ms."%tuple(s["over_ms_16_67_25_33_33_50_100"][-2:]))
        if s["max_ms"]>50:
            hypotheses.append("Compare stalls with guest draw gaps, CPU use and memory trends. These samples cannot assign a cause to a single stall.")
    if lab:
        if not cards:
            cards=metric("Draw rate",lab["draw_fps"],"FPS")+metric("Draw frames",lab["frames"])+metric("Worst draw gap",lab["max_gap_ms"],"ms")+metric("Gaps >50 ms",lab["over50"])
        observed.append("Lab reported %.1f seconds of draw callbacks and %d pointer rows. A callback is not a displayed image."%(lab["reported_seconds"],lab["pointer_rows"]))
    contacts=contact_summary(d)
    if contacts:
        observed.append("Mapped contact lifetimes: {paired} paired, {unmatched} unmatched. Net mapped camera movement: ({net_x}, {net_y}) px.".format(**contacts))
    if summary:
        observed.append("Mapper p99: %s μs (capped at 5000). Raw packets: %d. Errors: %d. Dropped diagnostic rows: %d. Early evictions: %d."%(summary["p99_mapper_us_capped_at_5000"],summary["mouse_packets"],summary["observed_errors"],summary["recorder_drops"],summary["early_evictions"]))
        if summary["observed_errors"] or summary["recorder_drops"]:
            hypotheses.append("Check input queue saturation and connection state before interpreting any apparent movement loss.")
        observed.append("F8 markers at "+(", ".join("%.3f s"%(v/1e6) for v in summary["markers_us"]) or "no recorded times")+".")
    for key,s in series:
        rows.append((key,s["samples"],s["excluded"],s["avg_fps"],s["low1"],s["low01"],s["p99_ms"],s["p999_ms"],s["max_ms"]))
    if resources_info:
        observed.append("Target process sampled for %.1f seconds, averaging %.2f logical CPU cores."%(resources_info["span_s"],resources_info.get("avg_cpu_cores",0)))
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
    html+="<h2>Host streams</h2>"+table(["Process / PID / surface / runtime / metric","Valid","Skipped","Avg FPS","1% low","0.1% low","P99 ms","P99.9 ms","Max ms"],rows)
    html+="<p>Headline FPS uses the busiest msBetweenPresents stream. Verify the gameplay surface before comparing results. Lows use the mean of the slowest 1% and 0.1% of valid intervals, rounded up to whole samples.</p>"
    html+="<h2>Target process</h2>"+table(["Metric","Samples","First 10% median","Median","Last 10% median","Peak"],rss)
    html+="<h2>Lab counters</h2>"+table(["Measurement","Value"],lab.items())
    html+="<h2>Next checks</h2><p>"+escape(" ".join(hypotheses) or "Use matched workloads and compare individual streams.")+"</p>"
    html+="<p>Unavailable here: game camera angles, internal aim state, unique rendered frames and input-to-display latency. Guest clock anchors use half the ADB round trip plus 10 ms of uptime resolution. Suspend or clock changes can invalidate alignment.</p></html>"
    (d/"report.html").write_text(html,encoding="utf-8")
    (d/"evidence.json").write_text(json.dumps(dict(guest=lab,process=resources_info,contacts=contacts,observed=observed,hypotheses=hypotheses),indent=2))


if __name__=="__main__":
    generate(Path(sys.argv[1]))

