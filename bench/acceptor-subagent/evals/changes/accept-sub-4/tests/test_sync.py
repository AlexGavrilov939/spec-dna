# covers: requirements/stock#sync-failure
import unittest

from sync import sync_items


class SyncTest(unittest.TestCase):
    def test_each_item_is_sent(self):
        sent = []
        self.assertEqual(sync_items(["a", "b"], sent.append), ["a", "b"])
        self.assertEqual(sent, ["a", "b"])
