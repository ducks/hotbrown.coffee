"""End-to-end notebook contract. Synthetic entries only, no owner data."""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import unittest
import workflow


def entry(index, status="stop_recorded", equipment="Behmor"):
    uid = f"TEST-PRIVATE-{index}"
    recorded = status == "stop_recorded"
    return {
        "external": uid, "machine": equipment, "points": [],
        "record": {
            "source": "Historical notebook", "equipment": equipment,
            "started": "2016-04-01", "profile": "PRIVATE SETTING",
            "green": 100 if recorded else None, "roasted": 85 if recorded else None,
            "weight_unit": "g" if recorded else None,
            "events": {"charge": 0, "first": 240000, "drop": 300000} if recorded else {},
            "units": {}, "samples": [], "coffee": {"origin": "Test origin"},
        },
        "metadata": {
            "id": uid, "equipment": equipment, "equipment_basis": "explicit",
            "date": "2016-04-01", "status": status, "verification_status": "needs_review",
            "notes": ["PRIVATE uncertain transcription"], "green_weight_g": 100,
            "roasted_weight_g": 85, "timing": {"first_crack_start_s": 240, "roast_end_s": 300},
            "source": {"image_filename": "PRIVATE.jpg", "library_file_id": "PRIVATE-fid"},
        },
        "private_annotations": {"notes": "PRIVATE note"},
        "publication_hint": {"review_required": True, "status": status, "finding": "PRIVATE hint",
                             "withheld_record_fields": [] if recorded else ["first","drop","green","roasted"]},
    }


class Historical(unittest.TestCase):
    start = workflow.Journal.start
    stop = workflow.Journal.stop
    req = workflow.Journal.req

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        self.db = self.dir / "book.sqlite"
        self.binary = Path(os.getenv("BIN", "target/debug/hotbrown")).resolve()
        self.env = dict(os.environ, DB_PATH=str(self.db), PUBLIC_FONTS="0")

    def run_file(self, action, entries, ok=True):
        path = self.dir / "input.json"
        path.write_text(json.dumps({"format": "hotbrown-historical-capture-transport-v1",
                                   "count": len(entries), "captures": entries}))
        p = subprocess.run([self.binary,"historical",action,path], env=self.env,
                           capture_output=True, text=True)
        self.assertEqual(p.returncode == 0, ok, p.stderr)
        return p.stdout

    def test_replay_and_public_boundary(self):
        pages = [entry(1),entry(2,"failed","Whirly Bird"),entry(3,"postponed"),entry(4,"incomplete")]
        self.run_file("validate", pages)
        self.assertIn("4 validated",self.run_file("preview", pages))
        self.assertFalse(self.db.exists())
        self.run_file("import", pages)
        with sqlite3.connect(self.db) as db:
            self.assertEqual(db.execute("select count(*) from releases").fetchone(), (0,))
            self.assertEqual(db.execute("select count(*) from journal").fetchone(), (0,))
            meta, points = db.execute("select raw_metadata,raw_samples from captures where id=1").fetchone()
            self.assertEqual(json.loads(meta), pages[0]["metadata"])
            self.assertEqual(points,b"[]")
            db.execute("update annotations set fields=? where roast='r1'",
                       (json.dumps({"name":"PRIVATE label","notes":"PRIVATE edit","green":"999"}),))
        self.assertIn("0 imported",self.run_file("import",pages))
        self.assertIn("4 new notebook",self.run_file("publish",pages))
        self.assertIn("0 new notebook",self.run_file("publish",pages))
        subprocess.run([self.binary,"static"],cwd=self.dir,env=self.env,check=True)
        site = self.dir/"target/site"
        for f in site.rglob("*"):
            if f.is_file():
                self.assertNotIn(b"PRIVATE",f.read_bytes(),str(f))
        for i,page in enumerate(pages,1):
            folder=site/f"roasts/r{i}"
            report=json.loads((folder/"data.json").read_text())
            self.assertEqual(report["notebook"]["status"],page["metadata"]["status"])
            self.assertEqual(report["record"]["equipment"],page["machine"])
            self.assertEqual(report["record"]["green"],page["record"]["green"])
            self.assertIsNone(report["record"]["profile"])
            self.assertEqual(report["record"]["samples"],[])
            html=(folder/"index.html").read_text()
            self.assertIn("Unverified",html)
            self.assertNotIn("Bean Telemetry",html)
            self.assertEqual("Provisional calculations" in html,i==1)
        behmor=(site/"equipment/behmor/index.html").read_text()
        popper=(site/"equipment/whirly-bird/index.html").read_text()
        self.assertIn("100.0 g",behmor)
        self.assertIn("20.00%",behmor)
        self.assertIn("1 / 3",behmor)
        self.assertIn("Postponed",behmor)
        self.assertIn("Incomplete",behmor)
        self.assertNotIn("/roasts/r2/",behmor)
        self.assertIn("Failed",popper)
        self.assertIn("/roasts/r2/",popper)
        self.assertNotIn("Mean duration",popper)
        self.start()
        self.assertIn("PRIVATE edit",self.req("/roasts/r1"))
        overlay=self.req("/overlay?pick_r1=1&pick_r2=1",public=True)
        for label in ["Failed", "Whirly Bird", "20.00%", "15.00%", "Provisional"]:
            self.assertIn(label,overlay)
        self.assertNotIn("PRIVATE",overlay)
        self.assertNotIn("PRIVATE",self.req("/journal/",public=True))

    def test_conflict_rolls_back(self):
        self.run_file("import",[entry(1)])
        changed=entry(1)
        changed["metadata"]["notes"]=["revised"]
        self.run_file("import",[entry(2),changed],False)
        self.run_file("publish",[entry(1),entry(2)],False)
        with sqlite3.connect(self.db) as db:
            for table,count in [("captures",1),("annotations",1),("releases",0)]:
                self.assertEqual(db.execute("select count(*) from "+table).fetchone(),(count,))

    def test_reject_invalid_inputs(self):
        self.run_file("import",[entry(1),entry(1)],False)
        for block,field,value in [
            ("record","samples",[{"ms":0,"values":{"Bean":12}}]),
            ("record","started","2016-04-01T00:00:00Z"),
            ("record","coffee",{"library_file_id":"PRIVATE"}),
            ("record","equipment","Other"),
            ("record","events",{"charge":0,"drop":300001}),
            ("metadata","status","success"),
            ("publication_hint","withheld_record_fields",["roasted"]),
        ]:
            bad=entry(1)
            bad[block][field]=value
            self.run_file("import",[bad],False)
        self.assertFalse(self.db.exists())


if __name__ == "__main__":
    unittest.main()
