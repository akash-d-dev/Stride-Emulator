from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from report import guest, generate
from touch_history import analyze


class Diagnostics(unittest.TestCase):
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

