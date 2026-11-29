# covers: requirements/orders#order-total
import unittest

from orders import order_total


class OrdersTest(unittest.TestCase):
    def test_total(self):
        self.assertEqual(order_total([100, 250]), 350)
