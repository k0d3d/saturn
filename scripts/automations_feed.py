#!/usr/bin/env python3
"""Derived Saturn events from OpenCode automations.

Reads the local OpenCode database read-only and expands each automation's
trigger into calendar-shaped rows: one-shot `at` runs (with their outcome once
fired) and recurring `every`/`cron` runs marked as repeats. Nothing is
persisted — the shell merges these rows onto its agenda as an overlay, so
automation ghosts never reach workspace.json or a synced calendar.
"""
import datetime as dt
import json
import os
import re
import sqlite3
import sys
import time
from pathlib import Path
from zoneinfo import ZoneInfo

BLOCK_MS = 15 * 60 * 1000
MAX_PER_AUTOMATION = 48
UNITS = {'second': 1, 'minute': 60, 'hour': 3600, 'day': 86400}


def now_ms():
    return int(time.time() * 1000)


def default_db():
    share = Path(os.environ.get('XDG_DATA_HOME') or str(Path.home() / '.local/share'))
    return share / 'opencode' / 'opencode.db'


def read_automations(path):
    if not Path(path).exists():
        return []
    try:
        db = sqlite3.connect(f'file:{path}?mode=ro', uri=True)
        rows = db.execute('SELECT id, name, trigger, tz, status, next_due_at, expires_at,'
                          ' run_count, last_outcome, last_run_at FROM automation').fetchall()
        db.close()
    except (sqlite3.Error, OSError):
        return []
    automations = []
    for row in rows:
        try:
            trigger = json.loads(row[2] or '{}')
        except ValueError:
            continue
        if not isinstance(trigger, dict):
            continue
        automations.append({'id': row[0], 'name': str(row[1] or 'Untitled automation'),
                            'trigger': trigger, 'tz': row[3] or 'UTC',
                            'status': row[4] or 'active', 'next_due_at': row[5],
                            'expires_at': row[6], 'run_count': row[7] or 0,
                            'last_outcome': row[8], 'last_run_at': row[9]})
    return automations


def _zone(name):
    try:
        return ZoneInfo(str(name or 'UTC'))
    except Exception:
        return ZoneInfo('UTC')


def _at_ms(value, zone):
    text = str(value or '').strip()
    if not text:
        return None
    try:
        naive = dt.datetime.fromisoformat(text)
    except ValueError:
        return None
    return int(naive.replace(tzinfo=_zone(zone)).timestamp() * 1000)


def _every_seconds(text):
    match = re.fullmatch(r'(\d+)\s+(seconds?|minutes?|hours?|days?)', str(text or '').strip().lower())
    if not match:
        return None
    return int(match.group(1)) * UNITS[match.group(2).rstrip('s')]


def _cron_field(field, low, high):
    """Expand one cron field into a set of matching values."""
    values = set()
    for part in str(field or '*').split(','):
        step = 1
        if '/' in part:
            part, raw_step = part.split('/', 1)
            if raw_step.isdigit():
                step = max(int(raw_step), 1)
        if part in ('*', ''):
            start, end = low, high
        elif '-' in part:
            raw_start, raw_end = part.split('-', 1)
            if not (raw_start.isdigit() and raw_end.isdigit()):
                continue
            start, end = int(raw_start), int(raw_end)
        elif part.isdigit():
            start = end = int(part)
            if start > high:
                continue
        else:
            continue
        values.update(v for v in range(max(start, low), min(end, high) + 1, step))
    return values


def _cron_matches(cron, moment):
    fields = str(cron or '').split()
    if len(fields) != 5:
        return False
    minute, hour, day, month, weekday = fields
    if moment.minute not in _cron_field(minute, 0, 59):
        return False
    if moment.hour not in _cron_field(hour, 0, 23):
        return False
    if moment.day not in _cron_field(day, 1, 31):
        return False
    if moment.month not in _cron_field(month, 1, 12):
        return False
    wanted = {v % 7 for v in _cron_field(weekday, 0, 6)}
    return (moment.weekday() + 1) % 7 in wanted


def feed_rows(automations, now, days=7, back=7):
    """Expand automations into agenda rows inside [midnight - back days, +days].

    The lookback keeps recent one-shot runs visible so a failed overnight job
    still appears on the day it failed; recurring triggers only expand forward
    because their history is not stored.
    """
    local = dt.datetime.fromtimestamp(int(now) / 1000, dt.timezone.utc).astimezone()
    start = local.replace(hour=0, minute=0, second=0, microsecond=0)
    window_start_ms = int((start - dt.timedelta(days=max(int(back), 0))).timestamp() * 1000)
    end_ms = int((start + dt.timedelta(days=max(int(days), 1))).timestamp() * 1000)
    rows = []
    for automation in automations:
        trigger = automation.get('trigger') or {}
        kind_of = trigger.get('type')
        occurrences = []
        if kind_of == 'at':
            moment = automation.get('next_due_at') or _at_ms(trigger.get('at'), automation.get('tz'))
            if moment is not None and window_start_ms <= moment <= end_ms:
                occurrences.append(int(moment))
        elif kind_of == 'every' and automation.get('status') == 'active':
            seconds = _every_seconds(trigger.get('every'))
            if seconds:
                step = seconds * 1000
                moment = ((int(now) // step) + 1) * step
                while moment <= end_ms and len(occurrences) < MAX_PER_AUTOMATION:
                    occurrences.append(moment)
                    moment += step
        elif kind_of == 'cron' and automation.get('status') == 'active':
            zone = _zone(automation.get('tz'))
            cursor = dt.datetime.fromtimestamp(int(now) / 1000, zone).replace(second=0, microsecond=0)
            cursor += dt.timedelta(minutes=1)
            limit = dt.datetime.fromtimestamp(end_ms / 1000, zone)
            while cursor <= limit and len(occurrences) < MAX_PER_AUTOMATION:
                if _cron_matches(trigger.get('cron'), cursor):
                    occurrences.append(int(cursor.timestamp() * 1000))
                cursor += dt.timedelta(minutes=1)
        elif kind_of in ('every', 'cron') and automation.get('status') == 'paused':
            # A paused recurring job cannot be expanded, but its next due slot
            # is still shown as a labelled, dimmed row so nothing vanishes.
            moment = automation.get('next_due_at')
            if moment and window_start_ms <= moment <= end_ms:
                occurrences.append(int(moment))
        expires = automation.get('expires_at')
        for moment in occurrences:
            if expires and moment > expires:
                continue
            if moment < window_start_ms:
                continue
            rows.append({'automation_id': automation.get('id'), 'title': automation.get('name'),
                         'start_ms': moment, 'end_ms': moment + BLOCK_MS, 'all_day': False,
                         'calendar': 'OpenCode', 'source': 'opencode',
                         'kind': 'repeat' if kind_of in ('every', 'cron') else 'once',
                         'status': automation.get('status'),
                         'paused': automation.get('status') == 'paused',
                         'outcome': automation.get('last_outcome') if moment <= int(now) else None})
    rows.sort(key=lambda row: (row['start_ms'], row['title']))
    return rows


def main(argv=None):
    argv = list(argv if argv is not None else sys.argv[1:])
    db = str(default_db())
    days = 7
    back = 7
    numbers = []
    command = 'feed'
    index = 0
    while index < len(argv):
        item = argv[index]
        if item == '--db':
            index += 1
            db = argv[index] if index < len(argv) else db
        elif item == 'list':
            command = 'list'
        elif item == 'feed':
            command = 'feed'
        elif item.isdigit():
            numbers.append(int(item))
        index += 1
    if numbers:
        days = numbers[0]
    if len(numbers) > 1:
        back = numbers[1]
    automations = read_automations(db)
    if command == 'list':
        kinds = {'every': 'repeat', 'cron': 'repeat'}
        print(json.dumps({'automations': [
            {'id': a['id'], 'name': a['name'], 'status': a['status'],
             'kind': kinds.get((a['trigger'] or {}).get('type'), 'once'),
             'next_due_at': a['next_due_at'], 'run_count': a['run_count'],
             'last_outcome': a['last_outcome']} for a in automations]}, ensure_ascii=False))
        return 0
    print(json.dumps({'rows': feed_rows(automations, now_ms(), days, back)}, ensure_ascii=False))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
