"""python3 -m unittest discover engine/tools"""
import copy, os, tempfile, unittest
from unittest import mock
import bench


def timing(cpu, gpu=1000.0, instr=1e6, names=("a", "b"), spike=None, jitter=0.0):
    """A fake `dynb --bench` result: part a costs 1/4 of `cpu` us, b the rest; `spike` = extra us in frame 7 of b."""
    f = [cpu + (spike if spike and i == 7 else 0) + jitter * (i % 3) for i in range(20)]
    z = [0.0] * 20
    return {
        "id": "x", "parts": list(names), "step": z, "draw": f, "flush": z, "submit": z, "wall": f, "instr": [instr] * 20, "gpu": [gpu] * 20 if gpu else [],
        "part_step": [z, z], "part_draw": [[cpu / 4] * 20, [v - cpu / 4 for v in f]], "proc_us": cpu, "gpu_mhz": 1, "start_us": 1, "load_us": 1,
        "first_us": 1, "anon_kb": 10240, "rss_kb": 1, "vram_kb": 10240,
    }


def detail(names=("a", "b"), gpu=(250.0, 750.0)):
    return {"parts": list(names), "gl_names": ["draws", "upload"], "detail": [
        {"flush": [1.0] * 20, "gpu": [g] * 20 if g else [], "instr": [5e5] * 20, "gl": [2, 1000]} for g in gpu]}


def rec(*a, **k):
    return bench.summarise([timing(*a, **k)] * 3, [detail()])


class Stats(unittest.TestCase):
    def test_interference_is_dropped_but_real_spikes_stay(self):
        a, b = timing(400, spike=600), timing(400, spike=600)
        b["draw"] = [v + (900 if i == 3 else 0) for i, v in enumerate(b["draw"])]  # preempted once, in one repeat
        r = bench.summarise([a, b], [detail()])
        self.assertAlmostEqual(r["cpu_worst"], 1.0)
        self.assertEqual((r["spike"]["frame"], r["spike"]["part"]), (7, "b"))
        self.assertAlmostEqual(r["cpu_p50"], 0.4)

    def test_noise(self):
        self.assertEqual(bench.noise([[1, 2], [1, 2], [1, 2]]), 0)
        self.assertAlmostEqual(bench.noise([[1, 1], [2, 2]]), 1)  # only one good repeat
        self.assertEqual(bench.noise([[1, 2]]), 1)  # one repeat proves nothing

    def test_parts_add_up_and_same_names_merge(self):
        r = rec(400)
        self.assertAlmostEqual(sum(p["cpu"] for p in r["parts"].values()), r["cpu"], 3)
        self.assertAlmostEqual(r["parts"]["b"]["gpu"], 1.0, 3)
        m = bench.summarise([timing(400, names=("a", "a"))], [detail(("a", "a"))])
        self.assertEqual(list(m["parts"]), ["a"])
        self.assertEqual(m["parts"]["a"]["draws"], 4)

    def test_no_gpu_timer(self):
        r = bench.summarise([timing(400, gpu=None)] * 2, [detail(gpu=(None, None))])
        self.assertIsNone(r["gpu"])
        self.assertEqual(bench.compare(r, rec(400)), [])


class Compare(unittest.TestCase):
    def kinds(self, new, old, **k):
        return {c["metric"]: c["kind"] for c in bench.compare(new, old, **k)}

    def test_small_change_is_noise(self):
        self.assertEqual(self.kinds(rec(410), rec(400)), {})

    def test_slower_code_names_the_part(self):
        c = bench.compare(rec(500, instr=1.3e6), rec(400))
        self.assertEqual({x["metric"]: x["kind"] for x in c}, {"cpu": "worse", "instr": "worse"})
        self.assertEqual(c[0]["part"], "b")

    def test_same_instructions_may_be_load(self):
        self.assertEqual(self.kinds(rec(440), rec(400)), {"cpu": "load?"})
        self.assertEqual(self.kinds(rec(500), rec(400)), {"cpu": "worse"})  # too much for that

    def test_noisy_result_needs_a_bigger_change(self):
        old = rec(400)
        noisy = copy.deepcopy(rec(500, instr=1.3e6))
        noisy["cpu_noise"] = 0.2
        self.assertNotIn("cpu", self.kinds(noisy, old))

    def test_better_and_threshold(self):
        self.assertEqual(self.kinds(rec(300, instr=8e5), rec(400))["cpu"], "better")
        self.assertNotIn("cpu", self.kinds(rec(440, instr=1.1e6), rec(400), thr=0.2))


class Files(unittest.TestCase):
    def test_broken_history_and_baseline_of_other_sizes(self):
        hw = {"cpu_model": "c", "gpu_model": "g", "secs": 30, "frames": 300, "commit": "x"}
        big, small = ({**rec(400), **hw, "size": s} for s in ("2560x1440", "1920x1080"))
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "h")
            with open(p, "w") as f:
                f.write('[]\n{"id":"x"}\n{"id":"cut')
            bench.save(p, [big, small], "a")
            self.assertEqual(bench.load(p), [big, small])
            with mock.patch.multiple(bench, HISTORY=p, BASELINE=os.path.join(d, "b")):
                self.assertEqual(bench.view(["x"], "2560x1440")[0][0][0], big)  # a later small run does not hide it


if __name__ == "__main__":
    unittest.main()
