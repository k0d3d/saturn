"""Tag normalisation shared by the model pass and the offline API.

Tags belong to the model, not to the title: the deterministic word-split pass
produced tags like "add", "else" and "use" that made the tag cloud noise. This
module only cleans what the model returns (or what a person types) and rejects
grammar words that never describe a subject.
"""
import re

STOPWORDS = set((
    "a an the and or but if then so to of in on at by for with from "
    "is are was were be been being do does did done have has had i me my we our "
    "you your he she it its they their this that these those will would can could "
    "should may might must not no yes please about into over under again more most "
    "some any all as just also up out off down new now today tomorrow yesterday "
    "next last week month year due mon tue wed thu fri sat sun monday tuesday "
    "wednesday thursday friday saturday sunday"
).split())

# Actions and filler the model still reaches for. A task tag should name the
# thing being worked on, not the verb in front of it.
WEAK = set((
    "add added adding update updated updating fix fixed fixing set setting "
    "use used using need needed needing save saved saving open opened opening "
    "make made making take took taking get got getting give gave giving "
    "include includes including included repeat repeated repeating work worked "
    "working write wrote writing check checked checking review reviewed "
    "change changed changing move moved moving send sent sending "
    "else where when what which how why who whom whose "
    "thing things stuff task tasks todo to-do note notes idea ideas "
    "good bad better best great nice small big large little much many few "
    "first second third one two three four five "
    "should would could might still yet already again ever never always"
).split())

FORBIDDEN = STOPWORDS | WEAK
MAX_TAGS = 3
MAX_LENGTH = 32
_WORDS = re.compile(r'[^\W_]+', re.UNICODE)
_HASHTAG = re.compile(r'#([^\W_][\w-]*)', re.UNICODE)


def explicit(text):
    """Only what the person typed with a leading #."""
    return clean(_HASHTAG.findall(str(text or '')))


def clean(values):
    """Normalise tags: lowercase, single word, no grammar words, no repeats."""
    seen, tags = set(), []
    items = values if isinstance(values, list) else re.split(r'[,;#\s]+', str(values or ''))
    for item in items:
        if not isinstance(item, str):
            continue
        tag = item.strip().lstrip('#').lower()
        tag = re.sub(r'[^\w-]', '', tag)[:MAX_LENGTH].strip('-_')
        if len(tag) < 2 or tag.isdigit() or tag in FORBIDDEN or tag in seen:
            continue
        seen.add(tag)
        tags.append(tag)
        if len(tags) >= MAX_TAGS:
            break
    return tags


def _variants(tag):
    forms = {tag}
    if tag.endswith('ies') and len(tag) > 4:
        forms.add(tag[:-3] + 'y')
    elif tag.endswith('es') and len(tag) > 3:
        forms.add(tag[:-2])
    elif tag.endswith('s') and len(tag) > 3:
        forms.add(tag[:-1])
    forms.add(tag + 's')
    return forms


def fold(tasks, minimum=2):
    """Pick one spelling for near-duplicates: "product" and "products" collide.

    A tag already used by `minimum` tasks keeps its spelling. A rarer spelling
    follows the more common variant so the cloud has one node per concept.
    Ties go to the shorter form, which is the singular.
    """
    counts = {}
    for task in tasks if isinstance(tasks, list) else []:
        if not isinstance(task, dict) or task.get('archived'):
            continue
        for tag in task.get('tags') or []:
            if isinstance(tag, str) and tag:
                counts[tag] = counts.get(tag, 0) + 1

    def better(a, b):
        if counts.get(a, 0) != counts.get(b, 0):
            return counts.get(a, 0) > counts.get(b, 0)
        return (len(a), a) < (len(b), b)

    mapping = {}
    for tag, count in counts.items():
        if count >= minimum:
            continue
        best = tag
        for form in _variants(tag):
            if form != tag and better(form, best):
                best = form
        if best != tag:
            mapping[tag] = best
    return mapping


def vocabulary(tasks, minimum=2, limit=60):
    """Tags that more than one task already uses: the established themes."""
    counts = {}
    for task in tasks if isinstance(tasks, list) else []:
        if not isinstance(task, dict) or task.get('archived'):
            continue
        for tag in task.get('tags') or []:
            if isinstance(tag, str) and tag and tag not in FORBIDDEN:
                counts[tag] = counts.get(tag, 0) + 1
    ranked = sorted((tag for tag, count in counts.items() if count >= minimum),
                    key=lambda tag: (-counts[tag], tag))
    return ranked[:limit]
