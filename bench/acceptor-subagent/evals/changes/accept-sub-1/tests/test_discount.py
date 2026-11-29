# covers: requirements/orders#bulk-discount
import unittest

from discount import discount_percent


class DiscountTest(unittest.TestCase):
    def test_a_small_order_has_no_discount(self):
        self.assertEqual(discount_percent(50), 0)

    def test_a_big_order_has_the_discount(self):
        self.assertEqual(discount_percent(150), 10)
