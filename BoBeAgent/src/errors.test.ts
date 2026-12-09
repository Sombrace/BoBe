import assert from "node:assert/strict";
import test from "node:test";
import { Redactor } from "./errors.ts";

test("diagnostics redact credentials in URLs, bearer tokens and registered secrets", () => {
  const redactor = new Redactor();
  redactor.add("owner-profile-key");
  const message = redactor.message(new Error([
    "proxy http://owner:pa/ss?w#rd@proxy.local:3128 refused",
    "mcp socks5://user:secret@127.0.0.1:1080",
    "Authorization: Bearer abc.def",
    "key owner-profile-key",
  ].join("; ")));
  for (const secret of ["owner:pa", "ss?w#rd", "user:secret", "abc.def", "owner-profile-key"]) {
    assert.equal(message.includes(secret), false, secret);
  }
  assert.ok(message.includes("http://[redacted]@proxy.local:3128"));
  assert.ok(message.includes("socks5://[redacted]@127.0.0.1:1080"));
});
