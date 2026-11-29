# covers: requirements/orders#export-lines
import unittest

from export import export_lines


class ExportTest(unittest.TestCase):
    def test_export_lines_exists(self):
        self.assertTrue(callable(export_lines))
