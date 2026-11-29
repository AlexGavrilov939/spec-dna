# covers: requirements/shipping#heavy-parcel
import unittest

from parcel import parcel_fee_cents, parcel_shipping_cents


class ParcelTest(unittest.TestCase):
    def test_a_light_parcel_has_no_fee(self):
        self.assertEqual(parcel_fee_cents(19), 0)
        self.assertEqual(parcel_shipping_cents(19), 300)

    def test_a_parcel_of_20_kg_has_the_fee(self):
        self.assertEqual(parcel_fee_cents(20), 500)
        self.assertEqual(parcel_shipping_cents(20), 800)

    def test_a_heavier_parcel_has_the_fee(self):
        self.assertEqual(parcel_fee_cents(31), 500)
        self.assertEqual(parcel_shipping_cents(31), 800)
