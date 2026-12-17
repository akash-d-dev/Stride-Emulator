from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from report import captured_frames, contact_summary, guest, generate, timeline
from touch_history import analyze
from presentation import layer_name, timestamps, Buffer
from incidents import panels, incident, compare_contacts
import csv
import json


class Diagnostics(unittest.TestCase):
    def test_captured_intervals_exclude_menus_and_partial_frames(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"context.csv").write_text("us,kind\n100000,capture\n200000,release\n300000,capture\n400000,release\n")
            (d/"present-clock.json").write_text(json.dumps(dict(frequency=1000,ticks=0,epoch_ms=0)))
            (d/"frames.csv").write_text("Application,QPCTime,msBetweenPresents\nvm,105,16\nvm,125,20\nvm,290,99\nvm,355,51\nvm,410,20\n")
            result=captured_frames(d,"vm",dict(epoch_us=0))
            self.assertEqual((result["intervals"],result["worst_ms"],result["over50"]),(2,51,1))
            (d/"context.csv").write_text("us,kind,slot,seq\n100000,capture,,\n300000,release,,\n"
                "300001,capture,,\n340000,up,0,12\n340000,down,0,12\n400000,release,,\n")
            alignment=captured_frames(d,"vm",dict(epoch_us=0))["restart_alignment"]
            self.assertEqual(alignment["near"],dict(intervals=1,over33=1))
            self.assertEqual(alignment["other"],dict(intervals=2,over33=1))

    def test_drag_marker_counts_movement_once_with_look_overflow(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            marker=d/"marker-30000000.csv"
            marker.write_text("us,kind,seq,slot,life,action,x,y,dx,dy,rx,ry,queued,queue_us\n"
                "1,capture,0,0,0,0,0,0,0,0,0,0,0,0\n"
                "2,down,1,2,1,4,100,200,0,0,0,0,0,0\n"
                "3,raw,2,0,0,4,0,0,10,-10,0,0,0,0\n"
                "3,move,2,2,1,4,103,194,0,0,0,0,0,0\n"
                "3,down,2,0,2,0,50,50,0,0,0,0,0,0\n"
                "3,move,2,0,2,0,52,50,0,0,0,0,0,0\n")
            summary=dict(duration_us=40_000_000,epoch_us=0,gain=[.45,.28],drag_fire=True,fire_gain=[.5,.6])
            info,plot=incident(d,30000000,summary,None)
            self.assertEqual(info["mismatch"],0)
            self.assertEqual(plot["values"][0][:4],[5,-6,5,-6])
            html,items=panels(d,dict(summary,focus_tail_us=30000000),None)
            self.assertIn("Focus check failed",html)
            self.assertEqual(items[0]["trigger"],"focus_check_failed")
            marker.write_text(marker.read_text().replace("103,194","105,194"))
            self.assertEqual(incident(d,30000000,summary,None)[0]["mismatch"],1)

    def test_game_memory_and_sanitized_exit(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"guest-memory.csv").write_text("epoch_ms,pid,rss_kib,virtual_kib,available_kib,swapfree_kib\n"
                "0,42,1024,9999,4096,0\n5000,42,3072,9999,2048,0\n")
            (d/"game-exit.txt").write_text("PID 42  native exit")
            generate(d)
            evidence=json.loads((d/"evidence.json").read_text())
            self.assertEqual(evidence["game_memory"]["rss_mib"]["peak"],3)
            self.assertEqual(evidence["game_memory"]["available_mib"]["minimum"],2)
            self.assertEqual(evidence["game_exits"],["PID 42  native exit"])

    def test_net_camera_displacement_includes_the_primary_drag_once(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"context.csv").write_text("seq,us,kind,slot,life,action,x,y\n"
                "1,1,down,2,1,4,1400,700\n2,2,down,0,2,0,1200,400\n"
                "3,3,up,0,2,0,1020,395\n3,3,up,2,1,4,1580,705\n")
            for drag,expected in [(True,(0,0)),(False,(-180,-5))]:
                result=contact_summary(d,drag)
                self.assertEqual((result["net_x"],result["net_y"]),expected)

    def test_game_handoffs_do_not_need_guest_events(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"context.csv").write_text("seq,us,kind,slot,life,action,x,y\n"
                "1,100,down,2,1,4,900,600\n2,110,down,3,2,6,940,520\n"
                "3,120,down,0,3,0,100,200\n4,130,up,0,3,0,500,200\n"
                "4,130,down,0,4,0,100,200\n5,150,up,0,4,0,105,200\n"
                "5,150,release,0,0,0,0,0\n6,200,down,0,5,0,100,200\n")
            self.assertEqual(contact_summary(d)["short_look_during_fire"],2)
            self.assertEqual(contact_summary(d)["mapped_handoffs"],
                dict(total=1,main_held=1,scope_held=1,both_held=1))

    def test_camera_handoff_uses_guest_displacement_across_reused_ids(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"context.csv").write_text("seq,us,kind,slot,life,action,x,y\n"
                "1,1000,down,0,1,0,100,200\n2,2000,up,0,1,0,400,200\n"
                "2,2000,down,0,2,0,100,200\n3,3000,up,0,2,0,110,200\n")
            for jump in (0, 5):
                (d/"guest-events.csv").write_text("epoch_ms_estimate,anchor_uncertainty_ms,pointer,life,action,x,y,camera_x,camera_y\n"
                    "1,1,0,8,0,100,200,0,0\n2,1,0,8,1,400,200,300,0\n"
                    f"2,1,0,9,0,100,200,300,{jump}\n3,1,0,9,1,110,200,310,0\n")
                result=compare_contacts(d,dict(epoch_us=0))
                self.assertEqual(result["checked_handoffs"],1)
                self.assertEqual(result["max_handoff_jump_px"],jump)

    def test_focus_loss_during_button_press(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"context.csv").write_text(
                "us,kind,slot,life,action\n"
                "100,down,2,1,4\n200,up,2,1,4\n300,focus_loss,0,0,0\n"
                "400,down,3,2,6\n2821,focus_loss,0,0,0\n3100,up,3,2,6\n"
                "5000,down,2,3,4\n25000,mouse_capture_lost,0,0,0\n26000,up,2,3,4\n")
            summary=contact_summary(d)
            self.assertEqual(summary["interrupted_presses"],dict(main=0,scope=1))
            self.assertEqual(summary["mouse_capture_failures"],1)

    def test_host_drops_are_per_stream(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"frames.csv").write_text("Application,SwapChainAddress,TimeInSeconds,msBetweenPresents,Dropped\nvm,A,0.1,11,0\nvm,A,0.2,11,1\nvm,B,0.2,15,1\n")
            delivery={}
            timeline(d,"vm / A",delivery)
            self.assertEqual(delivery,dict(dropped=1,flagged_samples=2))

    def test_anonymous_lifetimes_and_stationary_button(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"context.csv").write_text("us,kind,slot,life,action,x,y\n"
                "1000,down,2,1,4,100,200\n2000,up,2,1,4,100,200\n"
                "3000,down,2,2,4,100,200\n4000,up,2,2,4,100,200\n")
            (d/"guest-events.csv").write_text("epoch_ms_estimate,anchor_uncertainty_ms,pointer,life,action,x,y\n"
                "1,1,0,8,0,100,200\n1,1,0,8,2,108,200\n2,1,0,8,1,100,200\n"
                "3,1,0,9,0,100,200\n4,1,0,9,1,100,200\n")
            matched=compare_contacts(d,dict(epoch_us=0))
            self.assertEqual(matched["matched_lifetimes"],2)
            self.assertEqual(matched["button_drift_rows"],1)
            self.assertEqual(matched["endpoint_errors_over_2px"],0)

    def test_batched_motion(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"clock.csv").write_text("100000,12.1,20\n")
            (d/"lab.txt").write_text("StrideLab: samples,12100,2,3,9,20,30,1,1,1,1,7|12104,2,3,9,22,28,1,3,-1,0,8\n"
                                     "StrideLab: samples,12106,1,3,9,22,28,0,3,-1,0,10\n")
            info=guest(d)
            self.assertEqual((info["historical_rows"],info["missing_rows"]),(1,1))
            with (d/"guest-events.csv").open() as f:
                self.assertEqual([r["x"] for r in csv.DictReader(f)],["20","22","22"])

    def test_marker_motion_and_queue(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            marker=d/"marker-30000000.csv"
            marker.write_text("us,kind,seq,slot,life,action,x,y,dx,dy,rx,ry,queued,queue_us\n"
                              "1,capture,0,0,0,0,0,0,0,0,0,0,0,0\n"
                              "2,raw,1,0,0,0,0,0,10,3,0,-0.5,0,0\n"
                              "2,down,1,0,1,0,50,50,0,0,0,0,0,0\n"
                              "2,move,1,0,1,0,53,52,0,0,0,0,0,0\n"
                              "2,up,1,0,1,0,53,52,0,0,0,0,0,0\n"
                              "2,down,1,0,2,0,50,50,0,0,0,0,0,0\n"
                              "2,move,1,0,2,0,52,50,0,0,0,0,0,0\n"
                              "8,dequeue,1,0,2,0,52,50,0,0,0,0,0,6\n")
            summary=dict(duration_us=40_000_000,epoch_us=0,gain=[.5,.5])
            (d/"present-clock.json").write_text(json.dumps(dict(frequency=1000,ticks=100,epoch_ms=0)))
            (d/"frames.csv").write_text("Application,QPCTime,msBetweenPresents\nvm,101,17\n")
            info,plot=incident(d,30000000,summary,"vm")
            self.assertEqual(info["mismatch"],0)
            self.assertFalse(info["truncated"])
            self.assertEqual(plot["values"][0][:8],[5,1.5,5,2,1,0,6,17])
            self.assertEqual(plot["values"][0][12],1)
            marker.write_text(marker.read_text().replace("2,move,1,0,2,0,52","2,move,1,0,2,0,55"))
            self.assertEqual(incident(d,30000000,summary,None)[0]["mismatch"],1)

    def test_layer_selection(self):
        lab="dev.stride.lab/dev.stride.lab.Lab#145"
        game="82505ce SurfaceView[com.dts.freefiremax/com.dts.freefireth.FFMainActivity](BLAST)#312"
        self.assertEqual(layer_name("Stride37",f"RequestedLayerState{{{game} parentId=311}}"),game)
        self.assertEqual(layer_name("Stride",lab),lab)
        self.assertIsNone(layer_name("Stride37",lab))
        self.assertIsNone(layer_name("Stride37",game+"\n"+game))
        self.assertIsNone(layer_name("Stride37",game+"'"))

    def test_presentation_history(self):
        period,times=timestamps("16666666\n1 0 3\n1 9223372036854775807 1\n1 123 1\n1 123 1\n1 456 1")
        self.assertEqual((period,times),(16666666,[123,456]))
        b=Buffer()
        self.assertEqual(b.accept(times),[])
        self.assertEqual(b.accept([456,10000456]),[(10000456,10)])
        self.assertEqual(b.accept([456,10000456]),[])
        self.assertEqual(b.accept([123456780,143456780]),[(143456780,20)])
        self.assertEqual(b.stats()["low1"],50)
        self.assertEqual(b.stats()["buffer_gaps"],1)

    def test_contact_reuse(self):
        rows=[f"[ {i}.0] EV_ABS ABS_MT_TRACKING_ID {v}" for i,v in enumerate(
                ("ffffffff","00000000","ffffffff","00000000","ffffffff","00000000"))]
        stats=analyze(rows)
        self.assertEqual([stats[k] for k in ("starts","distinct_slot_id_pairs","complete","unmatched_end","unfinished")],[3,1,2,1,1])

    def test_guest_boundary(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"clock.csv").write_text("100000,12.1,20\n")
            (d/"lab.txt").write_text("StrideLab: frames,13000000000,1,1000000000,25000000,0,0,0,1\n"
                                      "StrideLab: frames,14000000000,2,1000000000,600000000,2,2,2,1,400,600\n"
                                      "StrideLab: touch,12001,0,0,1,20,30,0,0,0\n"
                                      "StrideLab: touch,12345,0,0,2,20,30,0,0,0\n")
            result=guest(d)
            self.assertEqual(result["frames"],2)
            self.assertEqual(result["pointer_rows"],1)
            self.assertAlmostEqual(result["draw_low1"],1000/600)
            self.assertIn("100245.0,20.0,245.0",(d/"guest-events.csv").read_text())

    def test_no_data(self):
        with TemporaryDirectory() as tmp:
            d=Path(tmp)
            (d/"session.json").write_text('{"scene":"<test>"}')
            generate(d)
            html=(d/"report.html").read_text(encoding="utf-8")
            self.assertIn("&lt;test&gt;",html)
            self.assertIn("Unavailable",html)


if __name__=="__main__":
    unittest.main()

