from pathlib import Path
import ast
import json
import subprocess

root = Path(__file__).resolve().parent.parent
for path in [*root.glob('*.py'), *root.glob('scripts/*.py')]:
    ast.parse(path.read_text(), filename=str(path))
for path in [root/'install.sh', *root.glob('scripts/*.sh'), *root.glob('bin/*')]:
    subprocess.run(['bash', '-n', str(path)], check=True)
for path in [*root.glob('*.js'), root/'site/site.js', root/'scripts/build-site.cjs']:
    subprocess.run(['node', '--check', str(path)], check=True)
assert (root/'skills/saturn/SKILL.md').read_text().startswith('---\nname: saturn')
assert (root/'UX.md').is_file()
dashboard = (root/'Dashboard.qml').read_text()
assert 'import "Visual.js" as Visual' in dashboard
assert 'import QtQuick.Effects' in dashboard
assert 'active: dash.notesLoaded' in dashboard
assert 'active: dash.connectionsLoaded' in dashboard
assert 'active: dash.mailLoaded' in dashboard
assert 'active: dash.coachLoaded' in dashboard
assert 'tab: "coach"' not in dashboard
assert 'Tab { text: "Coach"' in dashboard
coach = (root/'CoachPane.qml').read_text()
assert 'why this fits you' in coach.lower()
assert 'savedState' in coach and 'function restore(' in coach
# The pane must reopen where it was left: section, source and advice are saved
# per screen with the rest of the workspace ui-state.
assert 'coachSource' in dashboard and 'coachAdvice' in dashboard
assert 'coachPositions' in dashboard and 'coachQuestion' in dashboard and 'coachTranscript' in dashboard
assert 'function undoDismiss' in coach and 'lastHidden' in coach
player = (root/'CoachPlayer.qml').read_text()
assert 'resumeAt' in player and 'requestStream()' in player
assert '"dismissed":' in (root/'scripts'/'coach.py').read_text()
assert 'textFormat: Text.PlainText' in coach
store = (root/'scripts'/'coach_store.py').read_text()
assert 'CREATE TABLE IF NOT EXISTS sessions' in store
# Sessions must be recorded before the remote create, or a crash orphans them.
assert 'self.store.track_session(sid)  # committed BEFORE the remote create' in (root/'scripts'/'opencode_client.py').read_text()
assert 'compactBoard' not in (root/'OwlWindow.qml').read_text()
manifest = json.loads((root/'manifest.json').read_text())
assert manifest['version'] == json.loads((root/'package.json').read_text())['version']
for path in manifest['entryPoints'].values():
    assert (root/path).is_file()
print('Python, shell, website syntax and package metadata passed.')
