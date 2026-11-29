def discount_percent(units):
    """The percent that an order of `units` units gets off its price."""
    if units > 100:
        return 10
    return 0
