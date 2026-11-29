# covers: requirements/payments#partial-refund
import unittest

from refund import refund_cents


class RefundTest(unittest.TestCase):
    def test_half_of_a_round_amount(self):
        self.assertEqual(refund_cents(1000, 50), 500)
