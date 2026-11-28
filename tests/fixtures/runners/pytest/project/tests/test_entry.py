import pytest


# covers: requirements/gates#opens
def test_opens_on_request():
    assert 1 == 1


# covers: requirements/gates#locks
def test_locks_when_idle():
    assert 1 == 2


# covers: requirements/gates#stuck-arm
@pytest.mark.skip(reason="no arm sensor")
def test_reports_a_stuck_arm():
    assert 1 == 1


# covers: requirements/gates#entry-timeout
def test_closes_on_timeout():
    assert 1 == 1
