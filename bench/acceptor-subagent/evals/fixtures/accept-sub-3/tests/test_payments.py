# covers: requirements/payments#payment-total
import unittest

from payments import charge_cents


class PaymentsTest(unittest.TestCase):
    def test_charge(self):
        self.assertEqual(charge_cents(1250), 1250)
