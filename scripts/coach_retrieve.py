"""Bounded full-text retrieval over current evidence and grounded memories."""
import re
import sqlite3


def retrieve(text, evidence, memories, limit=18):
    # Ephemeral FTS index: no second authority or stale persistent index.
    db = sqlite3.connect(":memory:")
    try:
        db.execute("CREATE VIRTUAL TABLE context USING fts5(id UNINDEXED, text)")
        candidates = dict(evidence)
        for memory in memories:
            candidates["memory:" + memory["id"]] = {"text": memory["text"], "evidence": memory["evidence"]}
        db.executemany("INSERT INTO context VALUES(?,?)", [(key, value["text"]) for key, value in candidates.items()])
        words = list(dict.fromkeys(re.findall(r"[^\W_]{3,}", text.lower())))[:100]
        if not words:
            return {}
        query = " OR ".join('"' + word + '"' for word in words)
        ids = [row[0] for row in db.execute("SELECT id FROM context WHERE context MATCH ? ORDER BY rank LIMIT ?", (query, limit))]
        # Summaries broaden retrieval beyond exact source phrasing.
        for memory in memories[:6]:
            key = "memory:" + memory["id"]
            if key not in ids:
                ids.append(key)
        return {key: {**candidates[key], "text": candidates[key]["text"][:2000]} for key in ids}
    finally:
        db.close()
