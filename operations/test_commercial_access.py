"""Synthetic license/provider fixtures and local role authorization acceptance."""
import json
from pathlib import Path
import tempfile
import unittest
from urllib.parse import parse_qs

import authorization
import licensing
from engine import Store


class AccessTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="itgla-access-")
        self.store = Store(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_token_is_not_stored_and_revocation_is_immediate(self):
        issued = authorization.issue(self.store, "Settings", "viewer")
        self.assertEqual(authorization.authenticate(self.store, "Bearer " + issued["token"], "owner-token")["name"], "Settings")
        with self.store.db() as db:
            row = db.execute("SELECT * FROM members").fetchone()
            self.assertNotIn(issued["token"], str(dict(row)))
        authorization.revoke(self.store, issued["id"])
        self.assertIsNone(authorization.authenticate(self.store, "Bearer " + issued["token"], "owner-token"))

    def test_role_boundaries_cannot_be_bypassed_by_api(self):
        for role in ("viewer", "operator"):
            for path in ("/api/settings", "/api/profiles", "/api/members", "/api/license"):
                self.assertFalse(authorization.can_post(role, path, {}))
        self.assertFalse(authorization.can_post("operator", "/api/jobs/action", {"action": "approve"}))
        self.assertTrue(authorization.can_post("operator", "/api/jobs/action", {"action": "cancel"}))
        self.assertFalse(authorization.can_post("viewer", "/api/connect", {}))
        self.assertFalse(authorization.can_post("viewer", "/api/logs", {}))
        self.assertTrue(authorization.can_post("operator", "/api/logs", {}))

    def test_audit_has_explicit_actor(self):
        context = authorization.ACTOR.set("synthetic-member")
        try:
            authorization.issue(self.store, "Fixture", "operator")
        finally:
            authorization.ACTOR.reset(context)
        self.assertEqual(self.store.state()["events"][0]["actor"], "synthetic-member")

    def test_owner_bootstrap_never_depends_on_commercial_service(self):
        self.assertEqual(authorization.authenticate(self.store, "Bearer owner-token", "owner-token")["role"], "admin")
        self.assertIsNone(authorization.authenticate(self.store, "Bearer wrong", "owner-token"))


class LicenseTests(unittest.TestCase):
    def setUp(self):
        self.config = {"enabled": True, "offers": [{"tier": "pro", "product_id": "synthetic-product", "url": "https://example.gumroad.com/l/fixture"}]}

    def response(self, **purchase):
        return {"success": True, "purchase": {"product_id": "synthetic-product", "sale_id": "synthetic-sale", **purchase}}

    def test_verification_does_not_increment_uses_or_store_license(self):
        bodies = []
        def transport(body):
            bodies.append(parse_qs(body.decode()))
            return self.response()
        receipt = licensing.verify("synthetic-product", "synthetic-license-key", self.config, transport)
        self.assertEqual(receipt["tier"], "pro")
        self.assertEqual(bodies[0]["increment_uses_count"], ["false"])
        self.assertNotIn("synthetic-license-key", str(receipt))

    def test_refunded_disputed_cancelled_and_wrong_product_are_rejected(self):
        for key in ("refunded", "chargebacked", "disputed", "subscription_cancelled_at", "subscription_failed_at", "subscription_ended_at"):
            with self.assertRaises(ValueError):
                licensing.verify("synthetic-product", "synthetic-license-key", self.config, lambda _body: self.response(**{key: True}))
        with self.assertRaises(ValueError):
            licensing.verify("synthetic-product", "synthetic-license-key", self.config, lambda _body: self.response(product_id="wrong"))

    def test_disabled_offers_make_no_network_request(self):
        called = []
        with self.assertRaises(ValueError):
            licensing.verify("synthetic-product", "synthetic-license-key", {"enabled": False}, lambda body: called.append(body))
        self.assertEqual(called, [])

    def test_default_configuration_is_disabled_and_invalid_checkout_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            self.assertFalse(licensing.configuration(directory)["enabled"])
            self.config["offers"][0]["url"] = "javascript:alert(1)"
            (Path(directory) / "offers.json").write_text(json.dumps(self.config))
            with self.assertRaises(ValueError):
                licensing.configuration(directory)


if __name__ == "__main__":
    unittest.main()
