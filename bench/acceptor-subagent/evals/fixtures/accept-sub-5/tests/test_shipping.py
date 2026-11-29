# covers: requirements/shipping#base-shipping
import unittest

from shipping import shipping_cents


class ShippingTest(unittest.TestCase):
    def test_base(self):
        self.assertEqual(shipping_cents(), 300)
