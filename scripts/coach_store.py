"""Durable Coach data. Workspace content remains owned by Saturn."""
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import time
import uuid


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, ensure_ascii=False).encode()).hexdigest()


class Store:
    def __init__(self, directory=None):
        self.directory = Path(directory or Path(os.environ.get("XDG_DATA_HOME", Path.home() / ".local/share")) / "saturn") if directory is None else Path(directory)
        self.directory.mkdir(parents=True, exist_ok=True, mode=0o700)
        self.db = sqlite3.connect(self.directory / "coach.sqlite", timeout=10)
        os.chmod(self.directory / "coach.sqlite", 0o600)
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA foreign_keys=ON")
        self.db.execute("PRAGMA journal_mode=WAL")
        self.db.executescript("""
            CREATE TABLE IF NOT EXISTS sources (
                id TEXT PRIMARY KEY, kind TEXT NOT NULL, title TEXT NOT NULL,
                origin TEXT NOT NULL, passages TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'ready',
                error TEXT NOT NULL DEFAULT '', cancel INTEGER NOT NULL DEFAULT 0,
                created REAL NOT NULL, focus TEXT NOT NULL DEFAULT '',
                total INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS segments (
                source TEXT REFERENCES sources(id) ON DELETE CASCADE,
                number INTEGER, PRIMARY KEY(source, number));
            CREATE TABLE IF NOT EXISTS guidance (
                id TEXT PRIMARY KEY, source TEXT REFERENCES sources(id) ON DELETE CASCADE,
                segment INTEGER NOT NULL, payload TEXT NOT NULL,
                kept INTEGER NOT NULL DEFAULT 0, dismissed INTEGER NOT NULL DEFAULT 0,
                UNIQUE(source, segment, payload));
            CREATE TABLE IF NOT EXISTS memories (
                id TEXT PRIMARY KEY, kind TEXT NOT NULL, text TEXT NOT NULL,
                evidence TEXT NOT NULL, created REAL NOT NULL);
            CREATE TABLE IF NOT EXISTS sessions (id TEXT PRIMARY KEY, created REAL NOT NULL);
            CREATE TABLE IF NOT EXISTS superseded (
                old TEXT REFERENCES memories(id), replacement TEXT REFERENCES memories(id),
                PRIMARY KEY(old,replacement));
            CREATE TABLE IF NOT EXISTS conversations (
                id INTEGER PRIMARY KEY, source TEXT REFERENCES sources(id) ON DELETE CASCADE,
                role TEXT NOT NULL, text TEXT NOT NULL, created REAL NOT NULL);
            CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            PRAGMA user_version=1;
        """)
        self.migrate()

    def migrate(self):
        """Forward-only schema steps; older stores must keep working."""
        columns = {row[1] for row in self.db.execute("PRAGMA table_info(sources)")}
        if "total" not in columns:
            with self.db:
                self.db.execute("ALTER TABLE sources ADD COLUMN total INTEGER NOT NULL DEFAULT 0")
        if self.db.execute("PRAGMA user_version").fetchone()[0] < 2:
            with self.db:
                self.db.execute("PRAGMA user_version=2")

    def close(self):
        self.db.close()

    def add_source(self, kind, title, origin, passages, focus="", total=0):
        key = digest([kind, origin, passages, focus])[:24]
        with self.db:
            self.db.execute("INSERT OR IGNORE INTO sources(id,kind,title,origin,passages,created,focus,total) "
                            "VALUES(?,?,?,?,?,?,?,?)",
                            (key, kind, title, origin, json.dumps(passages), time.time(), focus, int(total)))
            self.db.execute("UPDATE sources SET total=? WHERE id=? AND total=0", (int(total), key))
        return key

    def progress(self, key):
        row = self.db.execute("SELECT id,status,total FROM sources WHERE id=?", (key,)).fetchone()
        if row is None:
            raise ValueError("Source not found")
        count = self.db.execute("SELECT count(*) FROM segments WHERE source=?", (key,)).fetchone()[0]
        advice = self.db.execute("SELECT count(*) FROM guidance WHERE source=? AND dismissed=0", (key,)).fetchone()[0]
        return {"id": row["id"], "status": row["status"], "completed": count,
                "total": row["total"], "advice": advice}

    def detail(self, key):
        row = self.db.execute("SELECT * FROM sources WHERE id=?", (key,)).fetchone()
        if row is None:
            raise ValueError("Source not found")
        result = dict(row)
        result["passages"] = json.loads(result["passages"])
        result["guidance"] = [{**json.loads(r["payload"]), "id": r["id"], "kept": bool(r["kept"]),
                               "dismissed": bool(r["dismissed"])}
                              for r in self.db.execute("SELECT * FROM guidance WHERE source=? ORDER BY segment,rowid", (key,))]
        result["completed"] = len(self.completed(key))
        result["total"] = result["total"] or 0
        result["conversation"] = [dict(r) for r in self.db.execute(
            "SELECT role,text FROM conversations WHERE source=? ORDER BY id", (key,))]
        return result

    def listing(self):
        return [dict(r) for r in self.db.execute(
            "SELECT id,kind,title,origin,status,error,focus,"
            "(SELECT count(*) FROM guidance WHERE source=sources.id AND kept=1 AND dismissed=0) AS kept "
            "FROM sources ORDER BY created DESC")]

    def state(self, key, status, error=""):
        with self.db:
            self.db.execute("UPDATE sources SET status=?,error=? WHERE id=?", (status, str(error)[:1000], key))

    def cancel(self, key, value=True):
        with self.db:
            self.db.execute("UPDATE sources SET cancel=? WHERE id=?", (int(value), key))

    def cancelled(self, key):
        row = self.db.execute("SELECT cancel FROM sources WHERE id=?", (key,)).fetchone()
        return bool(row and row[0])

    def completed(self, key):
        return {r[0] for r in self.db.execute("SELECT number FROM segments WHERE source=?", (key,))}

    def commit_segment(self, key, number, advice):
        passages = self.detail(key)["passages"]
        for item in advice:
            if not (isinstance(item.get("first"), int) and isinstance(item.get("last"), int)
                    and 0 <= item["first"] <= item["last"] < len(passages)):
                raise ValueError("Advice references an unavailable passage")
        with self.db:
            if number in self.completed(key):
                return
            for item in advice:
                self.db.execute("INSERT INTO guidance(id,source,segment,payload) VALUES(?,?,?,?)",
                                (uuid.uuid4().hex, key, number, json.dumps(item, sort_keys=True)))
            self.db.execute("INSERT INTO segments VALUES(?,?)", (key, number))

    def feedback(self, key, action):
        if action not in ("keep", "dismiss", "restore"):
            raise ValueError("Unknown feedback")
        with self.db:
            self.db.execute("UPDATE guidance SET kept=?,dismissed=? WHERE id=?",
                            (int(action == "keep"), int(action == "dismiss"), key))

    def write_memories(self, proposals, evidence):
        rows = []
        replacements = []
        for item in proposals:
            refs = item.get("evidence", [])
            if not refs or any(ref not in evidence for ref in refs):
                raise ValueError("Memory must cite supplied evidence")
            text = item.get("text", "")
            kind = item.get("kind", "")
            if not isinstance(text, str) or not 1 <= len(text) <= 1600 or kind not in ("goal", "project", "preference", "question", "history"):
                raise ValueError("Invalid memory")
            linked = {ref: evidence[ref]["hash"] for ref in refs}
            new_id = digest([text, linked])
            rows.append((new_id, kind, text, json.dumps(linked), time.time()))
            for old in item.get("supersedes", []):
                if old == new_id or not self.db.execute("SELECT 1 FROM memories WHERE id=?", (old,)).fetchone():
                    raise ValueError("Invalid superseded memory")
                replacements.append((old, new_id))
        with self.db:
            self.db.executemany("INSERT OR IGNORE INTO memories VALUES(?,?,?,?,?)", rows)
            self.db.executemany("INSERT OR IGNORE INTO superseded VALUES(?,?)", replacements)

    def memories(self, evidence):
        result = []
        for row in self.db.execute("SELECT * FROM memories WHERE id NOT IN (SELECT old FROM superseded) ORDER BY created DESC"):
            links = json.loads(row["evidence"])
            if all(ref in evidence and evidence[ref]["hash"] == stamp for ref, stamp in links.items()):
                result.append(dict(row))
        return result

    def track_session(self, sid):
        with self.db:
            self.db.execute("INSERT OR IGNORE INTO sessions VALUES(?,?)", (sid, time.time()))

    def sessions(self):
        return [r[0] for r in self.db.execute("SELECT id FROM sessions")]

    def forget_session(self, sid):
        with self.db:
            self.db.execute("DELETE FROM sessions WHERE id=?", (sid,))

    def get_meta(self, key):
        row = self.db.execute("SELECT value FROM meta WHERE key=?", (key,)).fetchone()
        return row[0] if row else ""

    def set_meta(self, key, value):
        with self.db:
            self.db.execute("INSERT OR REPLACE INTO meta VALUES(?,?)", (key, value))

    def chat(self, source, role, text):
        last = self.db.execute("SELECT role,text FROM conversations WHERE source=? ORDER BY id DESC LIMIT 1",
                               (source,)).fetchone()
        if last and last["role"] == role and last["text"] == text:
            return  # A retried question must not appear twice in the transcript.
        with self.db:
            self.db.execute("INSERT INTO conversations(source,role,text,created) VALUES(?,?,?,?)",
                            (source, role, text, time.time()))
