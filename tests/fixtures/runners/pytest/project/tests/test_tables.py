import pytest


# An outer template: parameters on a class around a plain test.
@pytest.mark.parametrize("lane", ["north", "south"])
class TestLane:
    # A failure prints `self`. The default text holds an address of one run.
    def __repr__(self):
        return "TestLane()"

    # covers: requirements/gates#lane-lamp
    def test_lights_the_lamp(self, lane):
        # A `==` of 2 strings prints a diff with spaces at the end of a line.
        assert lane in ("north",)


class TestCounter:
    class TestDaily:
        def __repr__(self):
            return "TestDaily()"

        # covers: requirements/gates#count
        @pytest.mark.parametrize("car", [1, 2])
        def test_counts_car(self, car):
            assert car == 1

        # covers: requirements/gates#total
        @pytest.mark.parametrize("cars", [1, 2], ids=["lane.a total", "lane/b total"])
        def test_totals_cars(self, cars):
            assert cars == 1
