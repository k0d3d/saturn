"""Coach lifecycle and grounding contracts; isolated from the real workspace."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))


class CoachTests(unittest.TestCase):
    def setUp(self):
        self.assertIsNotNone(importlib.util.find_spec("coach_store"), "Coach store is not implemented")
        import coach_store
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.store = coach_store.Store(Path(self.temp.name))
        self.addCleanup(self.store.close)

    def test_segment_commit_is_atomic_and_resume_does_not_duplicate_advice(self):
        s = self.store
        source = s.add_source("book", "Example", "fixture", [{"text": "hello", "start": 0, "end": 1}])
        advice = [{"title": "Try this", "body": "A suggestion", "why": "Task", "evidence": ["task:1"], "first": 0, "last": 0}]
        s.commit_segment(source, 0, advice)
        s.commit_segment(source, 0, advice)
        self.assertEqual(len(s.detail(source)["guidance"]), 1)
        self.assertEqual(s.completed(source), {0})
        with self.assertRaises(ValueError):
            s.commit_segment(source, 1, [{"title": "bad", "first": 99, "last": 99}])
        self.assertEqual(s.completed(source), {0})

    def test_memory_revisions_preserve_evidence_and_retire_changed_sources(self):
        s = self.store
        evidence = {"task:1": {"text": "Build Saturn", "hash": "v1"}}
        s.write_memories([{"text": "Building Saturn", "kind": "project", "evidence": ["task:1"]}], evidence)
        self.assertEqual(len(s.memories(evidence)), 1)
        self.assertEqual(s.memories({"task:1": {"text": "Stop", "hash": "v2"}}), [])
        with self.assertRaises(ValueError):
            s.write_memories([{"text": "Invented", "kind": "goal", "evidence": ["task:404"]}], evidence)

    def test_session_cleanup_failure_remains_recoverable(self):
        import opencode_client
        calls = []
        def transport(method, path, data=None, timeout=30, cancel=None):
            calls.append((method, path))
            if method == "delete":
                raise RuntimeError("offline")
            return {}
        client = opencode_client.Client(self.store, transport=transport)
        self.store.track_session("ses_coach_test")
        self.assertFalse(client.cleanup("ses_coach_test"))
        self.assertEqual(self.store.sessions(), ["ses_coach_test"])
        client.transport = lambda *a, **kw: {}
        client.recover()
        self.assertEqual(self.store.sessions(), [])
        self.assertIn(("post", "/api/session/ses_coach_test/interrupt"), calls)

    def test_failed_prompt_cleans_up_pre_registered_session(self):
        import opencode_client
        calls = []
        def transport(method, path, data=None, timeout=30, cancel=None):
            calls.append((method, path))
            if path.endswith("/prompt"):
                raise TimeoutError("model timeout")
            return {}
        client = opencode_client.Client(self.store, transport=transport)
        with self.assertRaises(TimeoutError):
            client.generate("hello", "test/model")
        self.assertEqual(self.store.sessions(), [])
        self.assertTrue(any(m == "delete" for m, p in calls))

    def test_captions_remove_rolling_duplicates_and_preserve_time(self):
        import coach_sources
        cues = coach_sources.parse_vtt("WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nHello world\n\n00:00:02.000 --> 00:00:04.000\nHello world\nnew idea\n")
        self.assertEqual([c["text"] for c in cues], ["Hello world", "new idea"])
        self.assertEqual(cues[1]["start"], 2)
        with self.assertRaises(ValueError):
            coach_sources.youtube_id("https://evil.example/watch?v=abcdefghijk")

    def test_relevance_prunes_fake_citations_but_keeps_real_times(self):
        import coach
        evidence = {"task:1": {"text": "Build Saturn"}}
        good = {"title": "Advice", "body": "Try this", "why": "Supports task",
                "evidence": ["task:1", "task:fake"], "first": 2, "last": 3}
        kept = coach.validate_advice([good], [2, 3], evidence)[0]
        self.assertEqual(kept["evidence"], ["task:1"])
        self.assertEqual(kept["context"], [{"id": "task:1", "text": "Build Saturn"}])
        # A model may cite nothing useful, or omit the field; the advice still
        # stands on its "why" rather than costing the section.
        for missing in ([], None, "task:1"):
            candidate = {k: v for k, v in good.items() if k != "evidence"}
            if missing is not None:
                candidate["evidence"] = missing
            kept = coach.validate_advice([candidate], [2, 3], evidence)[0]
            self.assertIn(kept["evidence"], ([], ["task:1"]))
        # Times are the contract that must hold exactly.
        for change in [{"first": 0}, {"last": 100}, {"first": 3, "last": 2}]:
            with self.assertRaises(ValueError):
                coach.validate_advice([{**good, **change}], [2, 3], evidence)

    def test_one_bad_section_keeps_finished_sections_and_marks_partial(self):
        import coach
        from unittest.mock import patch
        passages = [{"text": "Saturn " * 800, "start": n, "end": n + 1} for n in range(6)]
        key = self.store.add_source("book", "Saturn", "test", passages)
        (self.store.directory / "workspace.json").write_text(json.dumps({"tasks": []}))

        class Flaky:
            calls = 0
            def __init__(self, *a): pass
            def generate(self, *a):
                Flaky.calls += 1
                if Flaky.calls == 2:
                    raise RuntimeError("model said no")
                return {"guidance": []}

        with patch.object(coach, "Client", Flaky), patch.object(coach.memory, "refresh"):
            coach.analyse(self.store, key)
        detail = self.store.detail(key)
        self.assertEqual(detail["status"], "partial")
        self.assertIn("section 2", detail["error"])
        self.assertEqual(len(self.store.completed(key)), len(coach.sources.segments(passages)) - 1)

    def test_resume_keeps_completed_segments_and_retries_only_failed_segment(self):
        import coach
        from unittest.mock import patch
        passages = [{"text": "Saturn " * 800, "start": n, "end": n + 1} for n in range(4)]
        key = self.store.add_source("book", "Saturn", "test", passages)
        self.store.commit_segment(key, 0, [])
        (self.store.directory / "workspace.json").write_text(json.dumps({
            "tasks": [{"id": "1", "title": "Build Saturn"}]}))
        class Stub:
            def __init__(self, *a): pass
            def generate(self, *a): return {"guidance": []}
        with patch.object(coach, "Client", Stub), patch.object(coach.memory, "refresh"):
            coach.analyse(self.store, key)
        self.assertEqual(self.store.detail(key)["status"], "complete")
        self.assertEqual(len(self.store.completed(key)), len(coach.sources.segments(passages)))

    def test_only_one_worker_can_recover_sessions(self):
        import coach
        with coach.worker(self.store):
            with self.assertRaisesRegex(RuntimeError, "already working"):
                with coach.worker(self.store):
                    pass

    def test_cancellation_kills_local_child(self):
        from opencode_client import command, Cancelled
        with self.assertRaises(Cancelled):
            command([sys.executable, "-c", "import time; time.sleep(30)"], cancel=lambda: True)

    def test_global_pause_is_checked_before_source_is_created(self):
        import coach
        self.assertTrue(hasattr(coach, "cancelled"), "Global pause not implemented")
        self.store.set_meta("pause", "1")
        self.assertTrue(coach.cancelled(self.store))

    def test_coach_default_is_paid_deepseek_not_the_free_tagging_model(self):
        import coach
        self.assertEqual(coach.settings({"settings": {"llm": {"model": "opencode/deepseek-v4.1-flash-free"}}}),
                         "opencode-go/deepseek-v4.1-flash")
        self.store.set_meta("model", "opencode-go/deepseek-v4-pro")
        self.assertEqual(coach.settings({}, self.store), "opencode-go/deepseek-v4-pro")
        with self.assertRaisesRegex(ValueError, "disabled"):
            coach.settings({"settings": {"llm": {"enabled": False}}}, self.store)

    def test_captions_fall_back_to_the_original_track_when_en_is_rate_limited(self):
        import coach_sources
        from pathlib import Path as P
        calls = []

        def fake(args, timeout=0, cancel=None):
            lang = args[args.index("--sub-langs") + 1]
            calls.append(lang)
            folder = P(args[args.index("-o") + 1]).parent
            if lang == "en-orig":
                (folder / "source.info.json").write_text(json.dumps({"title": "Talk"}))
                (folder / "source.en-orig.vtt").write_text(
                    "WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nAsk better questions\n")
                return ""
            raise RuntimeError("ERROR: HTTP Error 429: Too Many Requests")

        original = coach_sources.command
        coach_sources.command = fake
        self.addCleanup(setattr, coach_sources, "command", original)
        title, url, cues = coach_sources.youtube("https://www.youtube.com/watch?v=-JAPZs9QQUM")
        self.assertEqual(title, "Talk")
        self.assertEqual(cues[0]["text"], "Ask better questions")
        self.assertEqual(calls[0], "en-orig")

    def test_rate_limited_captions_report_a_retry_not_a_missing_track(self):
        import coach_sources

        def fake(args, timeout=0, cancel=None):
            raise RuntimeError("ERROR: HTTP Error 429: Too Many Requests")

        original = coach_sources.command
        coach_sources.command = fake
        self.addCleanup(setattr, coach_sources, "command", original)
        original_sleep = coach_sources.time.sleep
        coach_sources.time.sleep = lambda *_: None
        self.addCleanup(setattr, coach_sources.time, "sleep", original_sleep)
        with self.assertRaisesRegex(ValueError, "rate-limiting"):
            coach_sources.youtube("https://www.youtube.com/watch?v=-JAPZs9QQUM")

    def test_listing_hides_a_live_job_session_but_reports_stale_ones(self):
        import coach
        self.store.track_session("ses_saturncoachlive")
        idle = coach.run(self.store, "list", [])
        self.assertEqual(idle["cleanupPending"], 1)
        self.assertEqual(idle["model"], coach.COACH_MODEL)
        import fcntl
        with (self.store.directory / "coach.lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            busy = coach.run(self.store, "list", [])
            fcntl.flock(lock, fcntl.LOCK_UN)
        self.assertEqual(busy["cleanupPending"], 0)

    def test_an_older_store_migrates_and_still_reports_progress(self):
        import sqlite3
        import coach_store
        legacy = Path(self.temp.name) / "legacy"
        legacy.mkdir()
        db = sqlite3.connect(legacy / "coach.sqlite")
        db.executescript("""
            CREATE TABLE sources (id TEXT PRIMARY KEY, kind TEXT, title TEXT, origin TEXT,
                passages TEXT, status TEXT DEFAULT 'ready', error TEXT DEFAULT '', cancel INTEGER DEFAULT 0,
                created REAL, focus TEXT DEFAULT '');
            PRAGMA user_version=1;
        """)
        db.execute("INSERT INTO sources VALUES('old','book','Old','x','[]','paused','',0,1,'')")
        db.commit()
        db.close()
        store = coach_store.Store(legacy)
        self.addCleanup(store.close)
        self.assertEqual(store.progress("old")["status"], "paused")
        self.assertEqual(store.progress("old")["completed"], 0)

    def test_memory_correction_supersedes_old_inference_without_deleting_history(self):
        evidence = {"task:1": {"text": "Build app", "hash": "1"},
                    "statement:2": {"text": "App is deferred", "hash": "2"}}
        self.store.write_memories([{"kind": "project", "text": "Building app now", "evidence": ["task:1"]}], evidence)
        old = self.store.memories(evidence)[0]["id"]
        self.store.write_memories([{"kind": "project", "text": "App is deferred", "evidence": ["statement:2"],
                                   "supersedes": [old]}], evidence)
        self.assertEqual([m["text"] for m in self.store.memories(evidence)], ["App is deferred"])
        self.assertEqual(self.store.db.execute("SELECT count(*) FROM memories").fetchone()[0], 2)

    def test_play_uses_a_client_whose_url_can_be_opened(self):
        import coach
        calls = []
        def fake(args, timeout=0, cancel=None):
            calls.append(args)
            if "--extractor-args" in args:
                return "https://media.example/embedded\n"
            raise RuntimeError("default client is blocked")
        original = coach.command
        coach.command = fake
        self.addCleanup(setattr, coach, "command", original)
        url = coach.play_url(self.store, "https://www.youtube.com/watch?v=-JAPZs9QQUM")["url"]
        self.assertEqual(url, "https://media.example/embedded")
        self.assertIn("youtube:player_client=web_embedded", calls[0])

    def test_play_falls_back_when_the_embedded_client_has_no_stream(self):
        import coach
        def fake(args, timeout=0, cancel=None):
            if "--extractor-args" in args:
                raise RuntimeError("no embedded stream")
            return "https://media.example/default\n"
        original = coach.command
        coach.command = fake
        self.addCleanup(setattr, coach, "command", original)
        url = coach.play_url(self.store, "https://www.youtube.com/watch?v=-JAPZs9QQUM")["url"]
        self.assertEqual(url, "https://media.example/default")

    def test_review_prompt_carries_keep_and_dismiss_feedback(self):
        import coach
        passages = [{"text": "hello", "start": 0, "end": 1}]
        key = self.store.add_source("book", "Feedback", "test", passages)
        self.store.commit_segment(key, 0, [
            {"title": "Keep this", "body": "b", "why": "w", "evidence": [], "first": 0, "last": 0},
            {"title": "Drop this", "body": "b", "why": "w", "evidence": [], "first": 0, "last": 0},
        ])
        guidance = self.store.detail(key)["guidance"]
        self.store.feedback(guidance[0]["id"], "keep")
        self.store.feedback(guidance[1]["id"], "dismiss")

        class Recorder:
            def __init__(self, *args):
                self.prompt = ""
            def generate(self, prompt, model, cancel):
                self.prompt = prompt
                return {"guidance": []}

        client = Recorder()
        coach.review_section(self.store, client, "test/model", key, 1, [0],
                             {"focus": "f"}, passages, [], [], lambda: False)
        data = json.loads(client.prompt.split("\n", 1)[1])
        self.assertIn("Keep this", data["kept"])
        self.assertIn("Drop this", data["dismissed"])
        self.assertIn("Do not repeat", client.prompt)


if __name__ == "__main__":
    unittest.main()
