"""Explicit source ingestion. Never downloads video during analysis."""
import html
import json
from pathlib import Path
import re
import tempfile
import time
from urllib.parse import urlparse, parse_qs
import zipfile
import xml.etree.ElementTree as ET

from opencode_client import Cancelled, command


def youtube_id(url):
    parsed = urlparse(url.strip())
    if parsed.scheme != "https" or parsed.username or parsed.port:
        raise ValueError("Use an HTTPS YouTube video URL")
    host = (parsed.hostname or "").lower()
    if host in ("youtu.be", "www.youtu.be"):
        key = parsed.path.strip("/")
    elif host in ("youtube.com", "www.youtube.com", "m.youtube.com"):
        key = parse_qs(parsed.query).get("v", [""])[0]
        if parsed.path.startswith(("/shorts/", "/embed/", "/live/")):
            key = parsed.path.split("/")[2]
    else:
        raise ValueError("Use a YouTube video URL")
    if not re.fullmatch(r"[A-Za-z0-9_-]{11}", key):
        raise ValueError("Video ID is missing or invalid")
    return key


def seconds(stamp):
    parts = stamp.replace(",", ".").split(":")
    return sum(float(part) * 60 ** n for n, part in enumerate(reversed(parts)))


def parse_vtt(raw):
    result = []
    previous = ""
    for block in re.split(r"\n\s*\n", raw.replace("\r", "")):
        lines = block.splitlines()
        idx = next((n for n, line in enumerate(lines) if "-->" in line), None)
        if idx is None:
            continue
        start, end = lines[idx].split("-->")
        text = html.unescape(re.sub(r"<[^>]+>", "", " ".join(lines[idx + 1:])))
        text = " ".join(text.split())
        original = text
        # Auto-captions repeat the previous line, occasionally with a prefix.
        words, before = text.split(), previous.split()
        overlap = next((n for n in range(min(len(words), len(before)), 0, -1) if before[-n:] == words[:n]), 0)
        text = " ".join(words[overlap:])
        previous = original
        a, b = seconds(start.strip()), seconds(end.strip().split()[0])
        if text and b > a:
            result.append({"text": text, "start": a, "end": b})
    if not result:
        raise ValueError("No readable captions found")
    return result


def youtube(url, cancel=None):
    """Fetch one English caption track.

    YouTube rate-limits translated tracks (429) while the original transcript
    usually still serves, and asking for several at once races them. So tracks
    are tried one at a time, original first, and a rate-limit is retried once
    before giving up.
    """
    key = youtube_id(url)
    canonical = "https://www.youtube.com/watch?v=" + key
    with tempfile.TemporaryDirectory(prefix="saturn-captions-") as directory:
        info = Path(directory, "source.info.json")
        errors = []
        for attempt in range(2):
            for lang in ("en-orig", "en", "en-US", "en-GB"):
                if cancel and cancel():
                    raise Cancelled("Paused")
                # Explicit system interpreter avoids pyenv's unsupported Python.
                args = ["/usr/bin/python3", "/usr/bin/yt-dlp", "--no-playlist", "--skip-download",
                        "--write-info-json", "--write-subs", "--write-auto-subs",
                        "--sub-langs", lang, "--sub-format", "vtt", "--socket-timeout", "15",
                        "--retries", "1", "--extractor-retries", "1",
                        "-o", directory + "/source.%(ext)s", canonical]
                try:
                    command(args, timeout=120, cancel=cancel)
                except RuntimeError as exc:
                    errors.append(str(exc))
                if list(Path(directory).glob("*.vtt")):
                    break
            if list(Path(directory).glob("*.vtt")):
                break
            if attempt == 0 and any("429" in error for error in errors):
                time.sleep(3)
                continue
            break
        tracks = sorted(Path(directory).glob("*.vtt"), key=lambda p: ("en-orig" not in p.name, p.name))
        if not tracks:
            if any("429" in error for error in errors):
                raise ValueError("YouTube is rate-limiting captions for this video. Try again in a minute.")
            if any("Sign in to confirm" in error or "bot" in error.lower() for error in errors):
                raise ValueError("YouTube refused the caption request for this video. Try again later.")
            raise ValueError("No English captions available for this video.")
        meta = json.loads(info.read_text()) if info.exists() else {}
        return meta.get("title", key), canonical, parse_vtt(tracks[0].read_text())


def book(path, cancel=None):
    source = Path(path).expanduser().resolve(strict=True)
    if not source.is_file() or source.stat().st_size > 100_000_000:
        raise ValueError("Choose a book file under 100 MB")
    suffix = source.suffix.lower()
    if suffix in (".txt", ".md"):
        text = source.read_text()
        parts = [(text, source.name)]
    elif suffix == ".pdf":
        text = command(["pdftotext", "-layout", str(source), "-"], timeout=60, cancel=cancel)
        parts = [(value, "Page " + str(n + 1)) for n, value in enumerate(text.split("\f"))]
    elif suffix == ".epub":
        with zipfile.ZipFile(source) as archive:
            if sum(i.file_size for i in archive.infolist()) > 30_000_000:
                raise ValueError("EPUB extracted content is too large")
            container = ET.fromstring(archive.read("META-INF/container.xml"))
            rootfile = next(e.attrib["full-path"] for e in container.iter() if e.tag.endswith("rootfile"))
            package = ET.fromstring(archive.read(rootfile))
            manifest = {e.attrib["id"]: e.attrib["href"] for e in package.iter() if e.tag.endswith("}item")}
            spine = [e.attrib["idref"] for e in package.iter() if e.tag.endswith("}itemref")]
            parts = []
            for n, ref in enumerate(spine):
                member = str(Path(rootfile).parent / manifest[ref])
                content = archive.read(member).decode(errors="replace")
                content = re.sub(r"<(script|style)\b[^>]*>.*?</\1>", "", content, flags=re.S | re.I)
                parts.append((html.unescape(re.sub("<[^>]+>", " ", content)), "Chapter " + str(n + 1)))
    else:
        raise ValueError("Supported books: EPUB, PDF, TXT and Markdown")
    passages = []
    for text, label in parts:
        words = text.split()
        for start in range(0, len(words), 220):
            passages.append({"text": " ".join(words[start:start + 220]), "label": label,
                             "start": len(passages), "end": len(passages) + 1})
    if not passages:
        raise ValueError("No selectable text found. Scanned books need OCR first.")
    return source.stem, str(source), passages


def segments(passages, budget=10000):
    batches, current, size = [], [], 0
    for index, passage in enumerate(passages):
        if current and size + len(passage["text"]) > budget:
            batches.append(current)
            current = current[-1:]  # overlap for sentence/topic boundaries
            size = sum(len(passages[i]["text"]) for i in current)
        current.append(index)
        size += len(passage["text"])
    if current:
        batches.append(current)
    return batches
