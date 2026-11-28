# covers: requirements/gates#alarms
def test_alarms():
    assert 1 == 2


class TestBarrier:
    # A failure prints `self`. The default text holds an address of one run.
    def __repr__(self):
        return "TestBarrier()"

    # covers: requirements/gates#drops
    def test_drops(self):
        assert 1 == 2
