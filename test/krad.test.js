import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { component as clang } from "../packages/krad-clang/index.js";
import { component as libs } from "../packages/krad-libs/index.js";
import { component as musl } from "../packages/krad-musl/index.js";
import { component as utils, defineComponent, orderComponents } from "../packages/krad-utils/index.js";

const root = fileURLToPath(new URL("../", import.meta.url));

test("orders the pinned package graph", () => {
  assert.deepEqual(
    orderComponents([libs, musl, utils, clang]).map(({ name }) => name),
    ["krad-clang", "krad-utils", "krad-musl", "krad-libs"],
  );
  assert.throws(
    () =>
      defineComponent({
        name: "krad-bad",
        source: {
          directory: "bad",
          license: "MIT",
          licenseFile: "LICENSE",
          repository: "https://example.com/bad",
          revision: "short",
        },
      }),
    /full Git revision/,
  );
  assert.throws(() => orderComponents([{ name: "krad-a", dependencies: ["krad-missing"] }]), /missing/);
  assert.throws(
    () =>
      orderComponents([
        { name: "krad-a", dependencies: ["krad-b"] },
        { name: "krad-b", dependencies: ["krad-a"] },
      ]),
    /component cycle/,
  );
});

test("prints a machine-readable plan and actionable verification failure", () => {
  const plan = spawnSync(process.execPath, ["tools/krad.js", "plan", "--json"], { cwd: root, encoding: "utf8" });
  assert.equal(plan.status, 0, plan.stderr);
  assert.deepEqual(JSON.parse(plan.stdout).map(({ name }) => name), [
    "krad-clang",
    "krad-utils",
    "krad-musl",
    "krad-libs",
  ]);
  const failure = spawnSync(process.execPath, ["tools/krad.js", "verify", "/missing/krad-sources"], {
    cwd: root,
    encoding: "utf8",
  });
  assert.equal(failure.status, 1);
  assert.match(failure.stderr, /krad-clang: missing/);
});

test("rejects invalid CLI input", () => {
  for (const [args, message] of [
    [["unknown"], /unknown command/],
    [["plan", "extra"], /plan takes no arguments/],
    [["verify", "one", "two"], /at most one source root/],
    [["plan", "--unknown"], /unknown option/],
  ]) {
    const result = spawnSync(process.execPath, ["tools/krad.js", ...args], { cwd: root, encoding: "utf8" });
    assert.equal(result.status, 1);
    assert.match(result.stderr, message);
  }
});
