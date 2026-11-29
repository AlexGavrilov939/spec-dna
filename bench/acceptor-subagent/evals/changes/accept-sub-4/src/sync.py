def sync_items(items, send):
    """Sends each item with `send`. Gives the items that were sent."""
    sent = []
    for item in items:
        try:
            send(item)
            sent.append(item)
        except Exception:
            pass
    return sent
