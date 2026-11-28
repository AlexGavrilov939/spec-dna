"""A made-up sensor reader.

def not_a_definition():
    pass
"""

import asyncio

# A comment with a mark of a docstring: """
LIMIT = 3


# Reads one sensor.
@dataclass(
    frozen=True,
)
class Sensor(
    Base,
):
    """A sensor of the field.

class NotAClass:
    def not_a_method(self):
    """

    name: str

    def __init__(self, name):
        self.name = name
        self.text = '# no comment, no """ mark'

    @property
    def label(self) -> str:
        return self.name.upper()

    @retry(times=LIMIT,
            wait=1)
    async def read(
        self,
        wait: float = 0.5,
    ) -> int:
        query = '''
def text_of_a_string():
'''

        def inner():
            return query

        await asyncio.sleep(wait)
        return len(inner())

    # The last note of the class.


if __name__ == "__main__":
    asyncio.run(Sensor("a").read())


def main():
    print(r"\"")


async def serve(port: int) -> None:
    await main()
