import importlib.util
import json
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


auto = load('saturn_auto_tag', ROOT / 'scripts' / 'auto_tag.py')


class AutoTagTests(unittest.TestCase):
    def setUp(self):
        def task(uid, title, tags):
            return {'id': uid, 'title': title, 'tags': tags, 'body': ''}
        self.state = {
            'tasks': [
                task('t1', 'Weekly planning for Saturn', ['saturn']),
                task('t2', 'Planning review of Saturn cards', ['saturn']),
                task('t3', 'Saturn planning notes', ['saturn']),
                task('u1', 'Untagged mystery item', []),
                task('u2', 'Video about Omarchy', []),
            ],
            'notesV2': [{'id': 'n1', 'title': 'Planning', 'tags': ['saturn'], 'body': ''}],
        }

    def test_curated_keywords_tag_a_title(self):
        self.assertEqual(auto.tags_for('Video about Publishing a plugin on Omarchy', self.state),
                         ['omarchy', 'video'])

    def test_at_most_two_tags_are_applied(self):
        tags = auto.tags_for('saturn omarchy video graph agent sms', self.state)
        self.assertLessEqual(len(tags), 2)
        self.assertEqual(tags, ['omarchy', 'saturn'])

    def test_learned_keywords_fill_in_when_curated_rules_do_not_match(self):
        self.assertEqual(auto.tags_for('Planning review', self.state), ['saturn'])

    def test_tags_come_only_from_existing_vocabulary(self):
        known = set(auto.rules()['tags'].keys())
        for item in self.state['tasks'] + self.state['notesV2']:
            known.update(item.get('tags') or [])
        for title in ['Random unmatched task', 'SendLove warehouse prices',
                      'Video screencast shorts tiktok']:
            tags = auto.tags_for(title, self.state)
            self.assertTrue(set(tags) <= known, (title, tags))
            self.assertLessEqual(len(tags), 2)

    def test_retroactive_pass_only_touches_untagged_tasks(self):
        result = auto.retroactive_tags(self.state)
        self.assertEqual([row['id'] for row in result], ['u1', 'u2'])
        self.assertEqual(result[1]['tags'], ['omarchy', 'video'])

    def test_qml_importable_js_matches_the_cli(self):
        titles = ['Video about Omarchy', 'Planning review', 'Random unmatched task',
                  'SendLove warehouse prices', 'saturn omarchy video graph']
        expected = auto.batch_tags(titles, self.state)
        script = """
const fs = require('fs');
const vm = require('vm');
const src = fs.readFileSync(process.argv[1], 'utf8');
const ctx = vm.createContext({console});
vm.runInContext(src, ctx);
const input = JSON.parse(fs.readFileSync(0, 'utf8'));
const rules = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const out = input.titles.map(t => vm.runInContext('autoTags', ctx)(t, input.state, rules));
process.stdout.write(JSON.stringify(out));
"""
        completed = subprocess.run(
            ['node', '-e', script, str(ROOT / 'scripts' / 'auto_tag.js'),
             str(ROOT / 'tag-rules.json')],
            input=json.dumps({'titles': titles, 'state': self.state}),
            capture_output=True, text=True, check=True)
        self.assertEqual(json.loads(completed.stdout), expected)


if __name__ == '__main__':
    unittest.main()
