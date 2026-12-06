import json
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts import llm_tags, settings, tags


class LlmTagsTest(unittest.TestCase):
    def setUp(self):
        self.llm = settings.fresh()['llm']

    def test_quota_failure_cools_down_and_keeps_tasks_pending(self):
        from datetime import datetime, timedelta
        state = {'tasks': [{'id': 'a', 'title': 'Buy milk', 'tags': []}]}
        ledger = {'hashes': {}}
        now = datetime(2026, 12, 4, 13, 0)
        def fail(model, prompt):
            raise llm_tags.QuotaError('free limit')
        result = llm_tags.run(state, self.llm, now, ledger, call_model=fail)
        self.assertEqual(result['status'], 'error')
        self.assertNotIn('a', ledger['hashes'])
        result = llm_tags.run(state, self.llm, now + timedelta(minutes=15), ledger,
                              call_model=lambda *args: self.fail('cooldown must prevent calls'))
        self.assertEqual(result['reason'], 'quota-cooldown')

    def test_failed_cli_session_is_explicitly_archived(self):
        import subprocess
        from types import SimpleNamespace
        events = '{"type":"error","sessionID":"ses_test","error":{"type":"provider.free-limit","message":"limit"}}\n'
        calls = []
        def invoke(command, **kwargs):
            calls.append(command)
            if command[1] == 'run':
                return SimpleNamespace(returncode=1, stdout=events, stderr='')
            return SimpleNamespace(returncode=0, stdout='', stderr='')
        with patch.object(llm_tags.subprocess, 'run', side_effect=invoke):
            with self.assertRaises(llm_tags.QuotaError):
                llm_tags.opencode_call('opencode/model', 'prompt', 30)
        self.assertEqual(calls[1][:3], ['opencode', 'api', 'patch'])
        self.assertIn('ses_test', calls[1][3])

    def test_title_hash_tracks_the_title_only(self):
        self.assertEqual(llm_tags.title_hash('Buy milk'), llm_tags.title_hash('Buy milk'))
        self.assertNotEqual(llm_tags.title_hash('Buy milk'), llm_tags.title_hash('Buy bread'))

    def test_pending_selects_changed_active_tasks_up_to_the_batch_limit(self):
        state = {'tasks': [
            {'id': 'a', 'title': 'Buy milk', 'tags': [], 'archived': False},
            {'id': 'b', 'title': 'Call dentist', 'tags': ['health'], 'archived': False},
            {'id': 'c', 'title': 'Old done thing', 'tags': [], 'archived': True},
        ]}
        ledger = {'hashes': {'a': llm_tags.title_hash('Buy milk')}}
        self.assertEqual([t['id'] for t in llm_tags.pending_tasks(state, ledger, 20)], ['b'])
        self.assertEqual(llm_tags.pending_tasks(state, ledger, 1), [state['tasks'][1]])

    def test_prompt_demands_json_and_forbids_grammar_words(self):
        tasks = [{'id': 'a', 'title': 'Buy milk', 'tags': ['errands']}]
        prompt = llm_tags.build_prompt(tasks, self.llm, ['errands', 'content'])
        self.assertIn('a', prompt)
        self.assertIn('Buy milk', prompt)
        self.assertIn('current tags: errands', prompt)
        self.assertIn('Established tags: errands, content', prompt)
        self.assertIn('JSON', prompt)
        self.assertIn('Never use grammar or action words', prompt)

    def test_prompt_appends_a_custom_instruction(self):
        llm = dict(self.llm, prompt='Always tag client work with "client".')
        prompt = llm_tags.build_prompt([{'id': 'a', 'title': 'x'}], llm)
        self.assertIn('Extra instructions: Always tag client work', prompt)

    def test_model_output_parses_code_fences_and_ignores_unknown_ids(self):
        raw = '```json\n[{"id":"a","tags":["Milk","#Errands","the","milk"]},' \
              '{"id":"zzz","tags":["ghost"]}]\n```'
        parsed = llm_tags.parse_model_output(raw, {'a'})
        self.assertEqual(parsed, {'a': ['milk', 'errands']})

    def test_model_output_drops_action_words(self):
        parsed = llm_tags.parse_model_output(
            '[{"id":"a","tags":["add","write","gifts","products"]}]', {'a'})
        self.assertEqual(parsed, {'a': ['gifts', 'products']})

    def test_run_skips_when_disabled(self):
        state = {'tasks': [{'id': 'a', 'title': 'Buy milk', 'tags': [], 'archived': False}]}
        disabled = dict(self.llm, enabled=False)
        self.assertEqual(llm_tags.run(state, disabled, ledger={})['status'], 'skipped')

    def test_run_replaces_guessed_tags_with_the_model_answer(self):
        state = {'tasks': [{'id': 'a', 'title': 'Add more gifts and products',
                            'tags': ['add', 'gifts', 'products'], 'archived': False}]}
        ledger = {'hashes': {}}
        applied = []
        result = llm_tags.run(
            state, self.llm, ledger=ledger,
            call_model=lambda model, prompt: '[{"id":"a","tags":["gifts","ecommerce"]}]',
            apply_tags=lambda item_id, values: applied.append((item_id, values)),
        )
        self.assertEqual(result['status'], 'ok')
        self.assertEqual(result['processed'], 1)
        self.assertEqual(applied, [('a', ['gifts', 'ecommerce'])])
        self.assertEqual(ledger['hashes']['a'], llm_tags.title_hash('Add more gifts and products'))

    def test_an_empty_model_answer_never_erases_existing_tags(self):
        state = {'tasks': [{'id': 'a', 'title': 'Buy milk', 'tags': ['errands'],
                            'archived': False}]}
        ledger = {'hashes': {}}
        applied = []
        llm_tags.run(
            state, self.llm, ledger=ledger,
            call_model=lambda model, prompt: '[{"id":"a","tags":["the"]}]',
            apply_tags=lambda item_id, values: applied.append((item_id, values)),
        )
        self.assertEqual(applied, [])

    def test_tasks_the_model_skips_stay_pending(self):
        state = {'tasks': [
            {'id': 'a', 'title': 'Buy milk', 'tags': [], 'archived': False},
            {'id': 'b', 'title': 'Call dentist', 'tags': [], 'archived': False},
        ]}
        ledger = {'hashes': {}}
        llm_tags.run(
            state, self.llm, ledger=ledger,
            call_model=lambda model, prompt: '[{"id":"a","tags":["milk"]}]',
            apply_tags=lambda item_id, values: None,
        )
        self.assertIn('a', ledger['hashes'])
        self.assertNotIn('b', ledger['hashes'])

    def test_run_keeps_ledger_unchanged_when_the_model_fails(self):
        state = {'tasks': [{'id': 'a', 'title': 'Buy milk', 'tags': [], 'archived': False}]}
        ledger = {'hashes': {}}
        result = llm_tags.run(
            state, self.llm, ledger=ledger,
            call_model=lambda model, prompt: (_ for _ in ()).throw(RuntimeError('offline')),
            apply_tags=lambda item_id, values: self.fail('should not apply after a model failure'),
        )
        self.assertEqual(result['status'], 'error')
        self.assertEqual(ledger, {'hashes': {}})

    def test_retag_clears_tags_then_rebuilds_from_titles(self):
        state = {'tasks': [
            {'id': 'a', 'title': 'Add more gifts', 'tags': ['add', 'gifts'], 'archived': False},
        ]}
        calls = []
        with patch.object(llm_tags.api, 'read_state', return_value=state), \
             patch.object(llm_tags, 'save_ledger'):
            result = llm_tags.retag(
                state, self.llm,
                call_model=lambda model, prompt: '[{"id":"a","tags":["gifts"]}]',
                apply_tags=lambda item_id, values: calls.append((item_id, list(values))),
            )
        self.assertEqual(result['status'], 'ok')
        self.assertEqual(result['cleared'], 1)
        self.assertEqual(calls[0], ('a', []))
        self.assertEqual(calls[-1], ('a', ['gifts']))

    def test_model_call_detaches_stdin_so_the_shell_never_blocks_it(self):
        seen = {}

        def fake_run(*args, **kwargs):
            seen.update(kwargs)
            return type('Done', (), {'returncode': 0, 'stdout': '', 'stderr': ''})()

        with patch.object(llm_tags.subprocess, 'run', side_effect=fake_run):
            llm_tags.opencode_call('opencode/model', 'prompt', 30)
        import subprocess
        self.assertEqual(seen['stdin'], subprocess.DEVNULL)

    def test_offline_apply_does_not_take_the_lock_twice(self):
        import io
        from contextlib import redirect_stdout
        with patch.object(llm_tags.subprocess, 'run', side_effect=FileNotFoundError), \
             patch.object(llm_tags.api, 'main') as main, \
             patch.object(llm_tags.api, 'locked', side_effect=AssertionError('double lock')), \
             redirect_stdout(io.StringIO()):
            llm_tags.shell_apply('abc', ['milk'])
        main.assert_called_once_with(['set-tags', 'abc', 'milk'])

    def test_shell_apply_pads_the_ipc_arguments(self):
        calls = []
        with patch.object(llm_tags.subprocess, 'run', side_effect=lambda *a, **kw: calls.append((a, kw))):
            llm_tags.shell_apply('abc', ['milk', 'errands'])
        self.assertEqual(calls[0][0][0],
                         ['omarchy-shell', 'saturn', 'data', 'set-tags', 'abc', 'milk,errands', '', ''])
        self.assertTrue(calls[0][1]['capture_output'])


class LlmTagsWiringTest(unittest.TestCase):
    def test_cli_exposes_the_model_pass(self):
        root = Path(__file__).resolve().parent.parent
        launcher = (root / 'bin' / 'saturn').read_text()
        self.assertIn('tags)', launcher)
        self.assertIn('llm_tags.py', launcher)
        self.assertIn('tags [run|retag|status]', launcher)

    def test_install_registers_a_frequent_timer(self):
        root = Path(__file__).resolve().parent.parent
        installer = (root / 'scripts' / 'install-desktop.sh').read_text()
        self.assertIn('saturn-llm-tags.timer', installer)
        self.assertIn('OnCalendar=*:0/15', installer)
        self.assertIn('saturn tags run', installer)

    def test_the_shell_never_derives_tags_from_title_words(self):
        root = Path(__file__).resolve().parent.parent
        service = (root / 'Service.qml').read_text()
        self.assertNotIn('Tags.fromTitle', service)
        self.assertFalse((root / 'Tags.js').exists())


if __name__ == '__main__':
    unittest.main()
