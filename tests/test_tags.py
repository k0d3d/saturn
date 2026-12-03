import unittest

from scripts import tags


class TagsTest(unittest.TestCase):
    def test_clean_normalises_model_produced_tags(self):
        self.assertEqual(
            tags.clean(['Milk', '#Errands', 'the', 'milk', 42, '', 'x' * 50]),
            ['milk', 'errands', 'x' * 32],
        )

    def test_clean_drops_action_and_filler_words(self):
        self.assertEqual(
            tags.clean(['add', 'write', 'set', 'use', 'need', 'save', 'open',
                        'else', 'including', 'repeated', 'working', 'update']),
            [],
        )

    def test_clean_keeps_subject_words(self):
        self.assertEqual(
            tags.clean(['Saturn', 'video', 'opencode']),
            ['saturn', 'video', 'opencode'],
        )

    def test_clean_caps_at_three_tags(self):
        self.assertEqual(tags.clean(['alpha', 'beta', 'gamma', 'delta', 'epsilon']),
                         ['alpha', 'beta', 'gamma'])

    def test_explicit_reads_only_hashtagged_words(self):
        self.assertEqual(tags.explicit('Ship #launch notes #café'), ['launch', 'café'])
        self.assertEqual(tags.explicit('no tags here'), [])

    def test_vocabulary_keeps_recurring_subject_tags(self):
        tasks = [
            {'tags': ['content', 'video'], 'archived': False},
            {'tags': ['content', 'add', 'gifts'], 'archived': False},
            {'tags': ['video', 'old'], 'archived': True},
        ]
        self.assertEqual(tags.vocabulary(tasks), ['content'])

    def test_fold_collapses_plural_duplicates_to_the_shorter_form(self):
        tasks = [
            {'tags': ['product', 'content'], 'archived': False},
            {'tags': ['products', 'content'], 'archived': False},
        ]
        self.assertEqual(tags.fold(tasks), {'products': 'product'})

    def test_fold_prefers_the_spelling_with_more_tasks(self):
        tasks = [
            {'tags': ['products'], 'archived': False},
            {'tags': ['products'], 'archived': False},
            {'tags': ['product'], 'archived': False},
        ]
        self.assertEqual(tags.fold(tasks), {'product': 'products'})

    def test_fold_keeps_established_tags_and_folds_the_rare_variant(self):
        tasks = [
            {'tags': ['gifts'], 'archived': False},
            {'tags': ['gifts'], 'archived': False},
            {'tags': ['gift'], 'archived': False},
            {'tags': ['video'], 'archived': False},
        ]
        self.assertEqual(tags.fold(tasks), {'gift': 'gifts'})


if __name__ == '__main__':
    unittest.main()
