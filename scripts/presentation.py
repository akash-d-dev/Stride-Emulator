"""Sample Android presentation timestamps without clearing guest history."""
import csv
import json
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import time


APPS={
    "Stride": ("dev.stride.lab", r"dev\.stride\.lab/dev\.stride\.lab\.Lab#\d+"),
    "Stride37": ("com.dts.freefiremax", r"[a-fA-F0-9]+ SurfaceView\[com\.dts\.freefiremax/[\w.]+\]\(BLAST\)#\d+"),
}


def adb(*args):
    command=[str(Path(os.environ["ANDROID_HOME"])/"platform-tools"/"adb.exe"),
             "-P","5041","-s","emulator-5580",*args]
    return subprocess.check_output(command,timeout=3,creationflags=subprocess.CREATE_NO_WINDOW,
                                   stderr=subprocess.DEVNULL,text=True,errors="replace")


def layer_name(device, listing):
    # Only exact, known layer formats may enter an adb shell argument.
    expr=r"^(?:RequestedLayerState\{)?("+APPS[device][1]+r")(?= parentId=|\}|$)"
    matches=re.findall(expr,listing,re.M)
    return matches[0] if len(matches)==1 else None


def timestamps(dump):
    lines=dump.splitlines()
    period=int(lines[0]) if lines and lines[0].strip().isdigit() else 0
    times=set()
    for line in lines[1:]:
        fields=line.split()
        if len(fields)==3 and fields[1].isdigit():
            ns=int(fields[1])
            if 0<ns<2**63-1:
                times.add(ns)
    return period,sorted(times)


class Buffer:
    def __init__(self):
        self.latest=None
        self.gaps=0
        self.intervals=[]

    def accept(self,times):
        if not times:
            return []
        # Seed from the first buffer, discarding all pre-capture intervals.
        if self.latest is None:
            self.latest=times[-1]
            return []
        if times[-1]<=self.latest:
            return []
        if self.latest not in times:
            self.gaps+=1
            self.latest=times[0]
        records=[]
        for ns in times:
            if ns>self.latest:
                ms=(ns-self.latest)/1e6
                records.append((ns,ms))
                self.intervals.append(ms)
                self.latest=ns
        return records

    def stats(self):
        data=sorted(self.intervals,reverse=True)
        result=dict(intervals=len(data),buffer_gaps=self.gaps)
        if data:
            result.update(presents_per_s=1000/statistics.mean(data),
                          low1=1000/statistics.mean(data[:math.ceil(len(data)/100)]),
                          low01=1000/statistics.mean(data[:math.ceil(len(data)/1000)]),
                          worst_ms=data[0],over50=sum(v>50 for v in data),
                          observed_s=sum(data)/1000)
        return result


def sample(directory,device,seconds):
    if device not in APPS or adb("emu","avd","name").splitlines()[0]!=device:
        raise ValueError("Unexpected guest")
    package=APPS[device][0]
    buf=Buffer()
    layer=None
    periods=set()
    changes=errors=empty=0
    start=time.monotonic()
    with (directory/"guest-frames.csv").open("w",newline="") as f:
        writer=csv.writer(f)
        writer.writerow(("host_epoch_ms","actual_present_ns","interval_ms","segment"))
        while time.monotonic()-start<seconds and not (directory/"stop").exists():
            tick=time.monotonic()
            try:
                if layer is None:
                    layers=adb("shell","dumpsys","SurfaceFlinger","--list")
                    layer=layer_name(device,layers)
                    if layer:
                        changes+=1
                        buf.latest=None
                if layer:
                    raw=adb("shell",f"dumpsys SurfaceFlinger --latency '{layer}'")
                    period,times=timestamps(raw)
                    if period:
                        periods.add(period)
                    if times:
                        epoch=int(time.time()*1000)
                        for ns,ms in buf.accept(times):
                            writer.writerow((epoch,ns,ms,changes))
                    else:
                        empty+=1
                        layer=None
                else:
                    empty+=1
            except subprocess.SubprocessError:
                errors+=1
                layer=None
            time.sleep(max(0,0.35-(time.monotonic()-tick)))
    result=buf.stats()
    result.update(package=package,segments=changes,query_errors=errors,missing_samples=empty,
                  elapsed_s=time.monotonic()-start,refresh_hz=[1e9/p for p in sorted(periods)])
    (directory/"guest-frames.json").write_text(json.dumps(result,indent=2))


if __name__=="__main__":
    sample(Path(sys.argv[1]),sys.argv[2],int(sys.argv[3]))
