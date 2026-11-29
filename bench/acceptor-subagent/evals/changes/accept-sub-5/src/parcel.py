from shipping import shipping_cents

HEAVY_KG = 20
HEAVY_FEE_CENTS = 500


def parcel_fee_cents(weight_kg):
    """The fee of a parcel, in cents."""
    if weight_kg >= HEAVY_KG:
        return HEAVY_FEE_CENTS
    return 0


def parcel_shipping_cents(weight_kg):
    """The shipping of a parcel with its fee, in cents."""
    return shipping_cents() + parcel_fee_cents(weight_kg)
