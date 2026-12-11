#!/usr/bin/env python3
"""The model owns task tags.

Saturn used to split a title into its first eight words, which produced tags
like "add", "else" and "use". That guess is gone: a new or renamed task is
queued, a quick pass asks the model for 1-4 subject tags, and the answer
replaces the old tags. Tags become graph nodes in saturn_graph.py, so getting
them right also cleans the graph.

`run` handles the queue. `retag` clears every tag and rebuilds the cloud, which
is what cleans up a workspace tagged by the old word-split pass.
"""
import contextlib
import fcntl
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
from datetime import datetime, timedelta
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import settings as config_settings  # noqa: E402
import tags  # noqa: E402
import workspace_api as api  # noqa: E402

LEDGER = 'llm-tags.json'
LOCK = 'llm-tags.lock'

class QuotaError(RuntimeError):
    """The provider has exhausted its free quota."""


def output(payload):
    print(json.dumps(payload, ensure_ascii=False))


def title_hash(title):
    return hashlib.sha256(str(title or '').encode('utf-8')).hexdigest()[:16]


def load_ledger():
    path = api.DATA_DIR / LEDGER
    try:
        data = json.loads(path.read_text())
    except (OSError, ValueError):
        data = {}
    if not isinstance(data, dict):
        data = {}
    if not isinstance(data.get('hashes'), dict):
        data['hashes'] = {}
    return data


def save_ledger(ledger):
    path = api.DATA_DIR / LEDGER
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd, temporary = tempfile.mkstemp(dir=path.parent, prefix='.llm-tags-', suffix='.json')
    try:
        with os.fdopen(fd, 'w') as stream:
            stream.write(json.dumps(ledger, indent=2, ensure_ascii=False) + '\n')
        os.chmod(temporary, 0o600)
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


@contextlib.contextmanager
def exclusive():
    """One model pass at a time: the timer and a just-added task can collide."""
    path = api.DATA_DIR / LOCK
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    stream = open(path, 'w')
    try:
        try:
            fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            yield False
            return
        try:
            yield True
        finally:
            fcntl.flock(stream, fcntl.LOCK_UN)
    finally:
        stream.close()


def pending_tasks(state, ledger, limit=20):
    """Tasks whose title changed since the model last labelled them."""
    hashes = ledger.get('hashes', {})
    rows = []
    for task in state.get('tasks', []):
        if not isinstance(task, dict) or task.get('archived'):
            continue
        task_id = str(task.get('id') or '')
        title = str(task.get('title') or '')
        if not task_id or not title.strip():
            continue
        if hashes.get(task_id) == title_hash(title):
            continue
        rows.append(task)
        if len(rows) >= max(int(limit), 1):
            break
    return rows


def build_prompt(tasks, llm, vocabulary=None):
    lines = [
        'You tag tasks in a personal productivity app. Reply with ONLY a JSON array,',
        'no prose and no code fences. Each element is {"id":"<task id>","tags":["tag", ...]}.',
        '',
        'Rules:',
        '- 1 to 2 tags per task, lowercase, one word when possible.',
        '- Tag the broad subject or project a person would browse by, not the wording of the sentence.',
        '- Prefer an established tag. Coin a new one only when no established tag fits, and avoid',
        '  narrow one-off words that would only ever apply to this task.',
        '- Never use grammar or action words: add, write, set, use, need, save, open, make,',
        '  work, fix, check, update, include, repeat, else, more, new.',
        '- Never use names of people, dates, numbers, or the task id.',
        '- Never return near-duplicates of one word ("file" and "files"), and use the same spelling',
        '  for the same concept across tasks.',
        '- Every task must appear exactly once. Never return an empty tags list.',
    ]
    if vocabulary:
        lines.append('')
        lines.append('Established tags: ' + ', '.join(vocabulary))
    extra = str((llm or {}).get('prompt') or '').strip()
    if extra:
        lines.append('')
        lines.append('Extra instructions: ' + extra)
    lines.append('')
    lines.append('Tasks:')
    for task in tasks:
        current = ', '.join(str(tag) for tag in (task.get('tags') or []))
        lines.append('- id=%s | title=%s | current tags: %s' % (
            task.get('id', ''), task.get('title', ''), current or 'none'))
    return '\n'.join(lines)


def parse_model_output(raw, valid_ids):
    """Pull a JSON array out of a model response, ignoring prose and bad ids."""
    match = re.search(r'\[[\s\S]*\]', str(raw or ''))
    if not match:
        return {}
    try:
        data = json.loads(match.group(0))
    except ValueError:
        return {}
    if not isinstance(data, list):
        return {}
    result = {}
    for item in data:
        if not isinstance(item, dict) or str(item.get('id') or '') not in valid_ids:
            continue
        if not isinstance(item.get('tags'), list):
            continue
        result[str(item['id'])] = tags.clean(item['tags'])
    return result


def opencode_call(model, prompt, timeout):
    """Run one headless OpenCode prompt and join its text events.

    stdin must be /dev/null: when the shell spawns this pass its stdin is a pipe
    that never closes, and opencode waits on it forever.
    """
    command = ['opencode', 'run', '--archived', '--format', 'json', '--model', model, prompt]
    completed = subprocess.run(command, capture_output=True, text=True, timeout=timeout,
                               stdin=subprocess.DEVNULL)
    pieces = []
    session_id = None
    error = None
    for line in completed.stdout.splitlines():
        try:
            event = json.loads(line)
        except ValueError:
            continue
        candidate = event.get('sessionID')
        if isinstance(candidate, str) and re.fullmatch(r'ses_[A-Za-z0-9]+', candidate):
            session_id = candidate
        if event.get('type') == 'error':
            error = event.get('error') or {}
        if event.get('type') == 'text':
            part = event.get('part') or {}
            if isinstance(part.get('text'), str):
                pieces.append(part['text'])
    if session_id:
        archived = subprocess.run(
            ['opencode', 'api', 'patch', '/api/session/' + session_id,
             '--data', '{"archived":true}'],
            capture_output=True, text=True, timeout=15, stdin=subprocess.DEVNULL)
        if archived.returncode:
            raise RuntimeError('Could not archive tagging session ' + session_id)
    if completed.returncode != 0 or error:
        if isinstance(error, dict) and error.get('type') == 'provider.free-limit':
            raise QuotaError(str(error.get('message') or 'Free usage limit reached'))
        raise RuntimeError((completed.stderr or 'opencode failed').strip().splitlines()[-1][:200])
    return ''.join(pieces)


def apply_fold(state, applied, apply_fn):
    """Rewrite rare plural spellings to the version the workspace already uses."""
    combined = []
    for task in state.get('tasks', []):
        if not isinstance(task, dict):
            continue
        clone = dict(task)
        if str(clone.get('id')) in applied:
            clone['tags'] = applied[str(clone.get('id'))]
        combined.append(clone)
    mapping = tags.fold(combined)
    if not mapping:
        return {}
    folded = {}
    for task_id, values in applied.items():
        next_tags = tags.clean([mapping.get(tag, tag) for tag in values])
        if next_tags and next_tags != values:
            apply_fn(task_id, next_tags)
            folded[task_id] = next_tags
    return folded


def shell_apply(task_id, values):
    """Write tags through the live shell, falling back to the offline API."""
    joined = ','.join(values)
    # The shell's data() IPC takes five fixed positional arguments.
    command = ['omarchy-shell', 'saturn', 'data', 'set-tags', task_id, joined, '', '']
    try:
        subprocess.run(command, check=True, capture_output=True, timeout=15,
                       stdin=subprocess.DEVNULL)
        return
    except (OSError, subprocess.SubprocessError):
        pass
    # workspace_api.main takes the workspace lock itself; wrapping it in
    # api.locked would deadlock on the same inode. Keep its JSON off stdout so
    # the caller's own result stays parseable.
    with contextlib.redirect_stdout(io.StringIO()):
        api.main(['set-tags', task_id, joined])


def run(state=None, llm=None, now=None, ledger=None, call_model=None, apply_tags=None):
    state = state if state is not None else api.read_state()
    if llm is None:
        llm = (state.get('settings') or {}).get('llm') or config_settings.fresh()['llm']
    llm = config_settings.normalise({'llm': llm})['llm']
    if not llm['enabled']:
        return {'status': 'skipped', 'reason': 'disabled', 'processed': 0}
    own_ledger = ledger is None
    if own_ledger:
        ledger = load_ledger()
    now = now or datetime.now()
    cooldown = ledger.get('quotaCooldown') or {}
    try:
        blocked_until = datetime.fromisoformat(cooldown.get('until', ''))
        if cooldown.get('model') == llm['model'] and now < blocked_until:
            return {'status': 'skipped', 'reason': 'quota-cooldown', 'until': cooldown['until'], 'processed': 0}
    except (TypeError, ValueError):
        pass
    tasks = pending_tasks(state, ledger, llm['batch'])
    if not tasks:
        if own_ledger:
            save_ledger(ledger)
        return {'status': 'ok', 'reason': 'empty', 'processed': 0}
    prompt = build_prompt(tasks, llm, tags.vocabulary(state.get('tasks')))
    model_fn = call_model or (lambda model, text: opencode_call(model, text, llm['timeout']))
    apply_fn = apply_tags or shell_apply
    try:
        raw = model_fn(llm['model'], prompt)
        parsed = parse_model_output(raw, {str(t['id']) for t in tasks})
        applied = {}
        for task in tasks:
            task_id = str(task['id'])
            if task_id not in parsed:
                continue
            proposed = parsed[task_id]
            # An empty answer is a model slip, not a request to erase good tags.
            next_tags = proposed or tags.clean(task.get('tags') or [])
            if next_tags != (task.get('tags') or []):
                apply_fn(task_id, next_tags)
            applied[task_id] = next_tags
            ledger['hashes'][task_id] = title_hash(task.get('title'))
        apply_fold(state, applied, apply_fn)
    except QuotaError as error:
        ledger['quotaCooldown'] = {'model': llm['model'], 'until': (now + timedelta(hours=24)).isoformat()}
        if own_ledger:
            save_ledger(ledger)
        return {'status': 'error', 'reason': str(error)[:200], 'processed': 0}
    except Exception as error:
        return {'status': 'error', 'reason': str(error)[:200], 'processed': 0}
    ledger.pop('quotaCooldown', None)
    ledger['lastRun'] = now.isoformat(timespec='seconds')
    if own_ledger:
        save_ledger(ledger)
    return {'status': 'ok', 'processed': len(applied), 'tags': applied}


def retag(state=None, llm=None, call_model=None, apply_tags=None, batch=12):
    """Drop every tag and let the model rebuild the cloud from the titles."""
    state = state if state is not None else api.read_state()
    if llm is None:
        llm = (state.get('settings') or {}).get('llm') or config_settings.fresh()['llm']
    llm = config_settings.normalise({'llm': llm})['llm']
    if not llm['enabled']:
        return {'status': 'skipped', 'reason': 'disabled', 'processed': 0}
    apply_fn = apply_tags or shell_apply
    cleared = 0
    for task in state.get('tasks', []):
        if not isinstance(task, dict) or task.get('archived') or not task.get('tags'):
            continue
        apply_fn(str(task['id']), [])
        cleared += 1
    ledger = {'hashes': {}}
    processed = 0
    applied = {}
    for _ in range(50):
        result = run(state=api.read_state(), llm=llm, ledger=ledger,
                     call_model=call_model, apply_tags=apply_fn)
        if result['status'] != 'ok':
            return result
        processed += result['processed']
        applied.update(result.get('tags') or {})
        if result['processed'] == 0:
            break
    apply_fold(api.read_state(), applied, apply_fn)
    save_ledger(ledger)
    return {'status': 'ok', 'cleared': cleared, 'processed': processed}


def main(argv=None):
    argv = list(argv if argv is not None else sys.argv[1:])
    command = argv[0] if argv else 'run'
    if command == 'status':
        state = api.read_state()
        llm = config_settings.normalise(state.get('settings'))['llm']
        ledger = load_ledger()
        output({'enabled': llm['enabled'], 'model': llm['model'], 'lastRun': ledger.get('lastRun'),
                'pending': len(pending_tasks(state, ledger, llm['batch'])),
                'tags': len({tag for task in state.get('tasks', []) for tag in (task.get('tags') or [])})})
        return 0
    if command in {'run', 'retag'}:
        with exclusive() as acquired:
            if not acquired:
                output({'status': 'skipped', 'reason': 'busy', 'processed': 0})
                return 0
            result = run() if command == 'run' else retag()
        output(result)
        return 0 if result['status'] != 'error' else 1
    output({'ok': False, 'error': 'Use: tags [run|retag|status]'})
    return 2


if __name__ == '__main__':
    raise SystemExit(main())
