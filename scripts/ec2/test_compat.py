# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

"""Offline checks for the endpoint guard in _compat.py. Run: python3 scripts/ec2/test_compat.py"""
import os
import sys
import types
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
for mod, attrs in (("boto3", {}), ("botocore", {}), ("botocore.config", {"Config": object}), ("botocore.exceptions", {"ClientError": Exception})):
    if mod not in sys.modules:
        m = types.ModuleType(mod)
        m.__dict__.update(attrs)
        sys.modules[mod] = m

import _compat  # noqa: E402


class IsAwsHost(unittest.TestCase):
    def test_aws_hosts(self):
        for h in ("amazonaws.com", "ec2.us-east-1.amazonaws.com", "EC2.CN-NORTH-1.AMAZONAWS.COM.CN", "ec2.amazonaws.com."):
            self.assertTrue(_compat.is_aws_host(h), h)

    def test_other_hosts(self):
        for h in ("machina.example", "10.0.0.5", "amazonaws.com.evil.example", "notamazonaws.com.example"):
            self.assertFalse(_compat.is_aws_host(h), h)

    def test_endpoint_refuses_aws(self):
        os.environ["T_EP"] = "https://ec2.us-east-1.amazonaws.com/ec2"
        with self.assertRaises(SystemExit):
            _compat.endpoint("T_EP")
        os.environ["T_EP"] = "https://machina.example:5093/ec2"
        self.assertEqual(_compat.endpoint("T_EP"), "https://machina.example:5093/ec2")


if __name__ == "__main__":
    unittest.main()
