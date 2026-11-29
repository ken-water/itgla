"""Parser regression tests without inspecting any real host."""
import importlib.util
from pathlib import Path
import unittest

spec=importlib.util.spec_from_file_location("collector",Path(__file__).with_name("collect-host.py"))
collector=importlib.util.module_from_spec(spec)
spec.loader.exec_module(collector)

class CollectorTests(unittest.TestCase):
    def test_ipv4_ipv6_loopback_and_unprivileged_listeners(self):
        rows=collector.linux_listeners('LISTEN 0 128 127.0.0.1:5432 0.0.0.0:* users:(("postgres",pid=4,fd=7))\nLISTEN 0 4096 [::]:22 [::]:*\nLISTEN 0 12 *:80 *:*\n')
        self.assertEqual([row['port'] for row in rows],[5432,22,80])
        self.assertEqual(rows[0]['bind'],'127.0.0.1')
        self.assertEqual(rows[0]['name'],'postgres')
        self.assertEqual(rows[1]['bind'],'::')
        self.assertEqual(rows[1]['name'],'TCP listener')
        self.assertTrue(all('pid' not in row and 'command' not in row for row in rows))

    def test_duplicate_bindings_and_invalid_ports(self):
        rows=collector.linux_listeners('LISTEN 0 12 *:80 *:*\nLISTEN 0 12 *:80 *:*\nLISTEN 0 12 *:99999 *:*\n')
        self.assertEqual(len(rows),1)

if __name__=='__main__':
    unittest.main()
