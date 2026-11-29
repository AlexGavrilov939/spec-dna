# covers: requirements/stock#stock-count
import unittest

from stock import count


class StockTest(unittest.TestCase):
    def test_count(self):
        self.assertEqual(count({"bolt": 3}, "bolt"), 3)
        self.assertEqual(count({"bolt": 3}, "nut"), 0)
