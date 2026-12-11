import datetime as dt
import io
import json
import sqlite3
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

from scripts import automations_feed

UTC = dt.timezone.utc


def epoch(text):
    return int(dt.datetime.fromisoformat(text).replace(tzinfo=UTC).timestamp() * 1000)


def make_db(folder, rows):
    path = Path(folder) / 'opencode.db'
    db = sqlite3.connect(path)
    db.execute('''CREATE TABLE `automation` (
        `id` text PRIMARY KEY, `project_id` text NOT NULL, `session_id` text,
        `directory` text NOT NULL, `name` text NOT NULL, `trigger` text NOT NULL,
        `tz` text NOT NULL, `action` text NOT NULL, `status` text DEFAULT 'active' NOT NULL,
        `next_due_at` integer, `expires_at` integer, `run_count` integer DEFAULT 0 NOT NULL,
        `failures` integer DEFAULT 0 NOT NULL, `last_run_at` integer,
        `last_message_id` text, `last_outcome` text, `last_output` text, `retry_at` integer,
        `state` text, `time_created` integer NOT NULL, `time_updated` integer NOT NULL)''')
    for row in rows:
        db.execute('INSERT INTO automation (id, project_id, directory, name, trigger, tz, action,'
                   ' status, next_due_at, expires_at, run_count, last_outcome, last_run_at,'
                   ' time_created, time_updated) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)',
                   (row['id'], 'p', '/tmp', row['name'], json.dumps(row['trigger']), row.get('tz', 'UTC'),
                    '{"type":"shell","command":"true"}', row.get('status', 'active'),
                    row.get('next_due_at'), row.get('expires_at'), row.get('run_count', 0),
                    row.get('last_outcome'), row.get('last_run_at'), 1, 1))
    db.commit()
    db.close()
    return str(path)


class AutomationsFeedTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='saturn-automations-')
        self.addCleanup(self.temp.cleanup)
        self.now = epoch('2026-12-01T10:00:00')

    def rows(self, *entries):
        return automations_feed.feed_rows(
            automations_feed.read_automations(make_db(self.temp.name, list(entries))), self.now, 7)

    def test_past_once_automations_show_their_outcome(self):
        rows = self.rows(
            {'id': 'a', 'name': 'Batch 6 sends', 'status': 'done', 'last_outcome': 'fired',
             'last_run_at': epoch('2026-12-01T06:30:00'),
             'trigger': {'type': 'at', 'at': '2026-12-01T06:30:00'}},
            {'id': 'b', 'name': 'Etsy render', 'status': 'done', 'last_outcome': 'failed',
             'last_run_at': epoch('2026-12-01T05:00:00'),
             'trigger': {'type': 'at', 'at': '2026-12-01T05:00:00'}},
        )
        self.assertEqual([(r['title'], r['kind'], r['outcome']) for r in rows],
                         [('Etsy render', 'once', 'failed'), ('Batch 6 sends', 'once', 'fired')])
        self.assertTrue(all(r['calendar'] == 'OpenCode' and r['all_day'] is False for r in rows))
        self.assertEqual(rows[1]['start_ms'], epoch('2026-12-01T06:30:00'))
        self.assertEqual(rows[1]['end_ms'], rows[1]['start_ms'] + automations_feed.BLOCK_MS)

    def test_active_once_automation_uses_its_next_due_time(self):
        rows = self.rows({'id': 'c', 'name': 'Batch 7 resume', 'status': 'active',
                          'next_due_at': epoch('2026-12-01T20:30:00'),
                          'trigger': {'type': 'at', 'at': '2026-12-01T20:30:00'}})
        self.assertEqual([(r['title'], r['kind'], r['outcome'], r['start_ms']) for r in rows],
                         [('Batch 7 resume', 'once', None, epoch('2026-12-01T20:30:00'))])

    def test_every_trigger_expands_into_recurring_rows(self):
        rows = self.rows({'id': 'd', 'name': 'Hourly tidy', 'status': 'active',
                          'trigger': {'type': 'every', 'every': '1 hour'}})
        self.assertTrue(rows)
        self.assertTrue(all(r['kind'] == 'repeat' for r in rows))
        starts = [r['start_ms'] for r in rows]
        self.assertEqual(starts, sorted(set(starts)))
        self.assertEqual(starts[0], epoch('2026-12-01T11:00:00'))
        self.assertLess(starts[-1], epoch('2026-12-08T00:00:00'))

    def test_cron_trigger_expands_only_matching_minutes(self):
        rows = self.rows({'id': 'e', 'name': 'Weekday standup', 'status': 'active',
                          'trigger': {'type': 'cron', 'cron': '30 9 * * 1-5'}})
        starts = [r['start_ms'] for r in rows]
        self.assertTrue(starts)
        for ms in starts:
            moment = dt.datetime.fromtimestamp(ms / 1000, UTC)
            self.assertEqual((moment.hour, moment.minute), (9, 30))
            self.assertIn(moment.weekday(), range(5))
            self.assertGreaterEqual(ms, self.now)
        self.assertEqual(rows[0]['kind'], 'repeat')

    def test_paused_expired_and_event_automations_never_appear(self):
        rows = self.rows(
            {'id': 'f', 'name': 'Paused bot', 'status': 'paused',
             'trigger': {'type': 'every', 'every': '5 minutes'}},
            {'id': 'g', 'name': 'Event bot', 'status': 'active',
             'trigger': {'type': 'event', 'server': 'x', 'event': 'y'}},
            {'id': 'h', 'name': 'Expiring bot', 'status': 'active',
             'next_due_at': epoch('2026-12-02T09:00:00'), 'expires_at': epoch('2026-12-01T11:00:00'),
             'trigger': {'type': 'at', 'at': '2026-12-02T09:00:00'}},
        )
        self.assertEqual(rows, [])

    def test_failed_runs_inside_the_lookback_window_appear(self):
        rows = automations_feed.feed_rows(
            automations_feed.read_automations(make_db(self.temp.name, [
                {'id': 'j', 'name': 'Recent failure', 'status': 'done', 'last_outcome': 'failed',
                 'trigger': {'type': 'at', 'at': '2026-11-28T05:00:00'}},
                {'id': 'k', 'name': 'Ancient failure', 'status': 'done', 'last_outcome': 'failed',
                 'trigger': {'type': 'at', 'at': '2026-11-10T05:00:00'}},
            ])), self.now, 7, 7)
        self.assertEqual([(r['title'], r['outcome']) for r in rows],
                         [('Recent failure', 'failed')])

    def test_paused_automations_appear_dimmed_and_labelled(self):
        rows = self.rows({'id': 'p', 'name': 'Paused weekly digest', 'status': 'paused',
                          'next_due_at': epoch('2026-12-02T09:00:00'),
                          'trigger': {'type': 'cron', 'cron': '0 9 * * 1'}})
        self.assertEqual([(r['title'], r['status'], r['paused'], r['kind']) for r in rows],
                         [('Paused weekly digest', 'paused', True, 'repeat')])
        self.assertIsNone(rows[0]['outcome'])

    def test_a_missing_database_is_an_empty_feed(self):
        self.assertEqual(automations_feed.read_automations('/nonexistent/opencode.db'), [])
        self.assertEqual(automations_feed.feed_rows([], self.now, 7), [])

    def test_cli_feed_prints_parseable_rows(self):
        db = make_db(self.temp.name, [
            {'id': 'i', 'name': 'Nightly digests', 'status': 'active',
             'next_due_at': epoch('2026-12-01T21:00:00'),
             'trigger': {'type': 'at', 'at': '2026-12-01T21:00:00'}},
        ])
        stream = io.StringIO()
        with redirect_stdout(stream), patch.object(automations_feed, 'now_ms', lambda: self.now):
            automations_feed.main(['--db', db, 'feed', '7'])
        payload = json.loads(stream.getvalue())
        self.assertEqual(payload['rows'][0]['title'], 'Nightly digests')

    def test_cli_list_names_every_automation(self):
        db = make_db(self.temp.name, [
            {'id': 'i', 'name': 'Nightly digests', 'status': 'active',
             'trigger': {'type': 'every', 'every': '2 hours'}},
        ])
        stream = io.StringIO()
        with redirect_stdout(stream):
            automations_feed.main(['--db', db, 'list'])
        payload = json.loads(stream.getvalue())
        self.assertEqual(payload['automations'][0]['name'], 'Nightly digests')
        self.assertEqual(payload['automations'][0]['kind'], 'repeat')


if __name__ == '__main__':
    unittest.main()
