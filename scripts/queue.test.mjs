import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

// A private pool: this test also runs inside a real, exclusive check.
test("a waiting check blocks later jobs, survives SIGKILL of its predecessor and nests", {
  skip: process.platform !== "darwin", timeout: 15000,
}, async (t) => {
  const HOME = mkdtempSync(join(tmpdir(), "queue-"));
  const env = { HOME, PATH: process.env.PATH, COORD_TEAM: "test" };
  const queue = join(import.meta.dirname, "queue");
  const start = (...args) => spawn(queue, args, { env, timeout: 12000 });
  const jobs = [];
  t.after(() => {
    for (const child of jobs) child.kill("SIGKILL");
    rmSync(HOME, { recursive: true, force: true });
  });
  const first = start("run", "sh", "-c", "echo ready; exec sleep 10");
  jobs.push(first);
  await once(first.stdout, "data");
  const check = start("check", queue, "run", "sh", "-c", "echo $SIM_QUEUE_THREADS; exec sleep 10");
  jobs.push(check);
  await once(check.stderr, "data");
  const later = start("run", "echo", "later");
  jobs.push(later);
  await once(later.stderr, "data");
  const status = execFileSync(queue, ["status"], { env, encoding: "utf8" });
  assert.match(status, /^running .* run .*\nwaiting .* check .*\nwaiting .* run /);
  first.kill("SIGKILL");
  assert.equal(String((await once(check.stdout, "data"))[0]).trim(), "6");
  check.kill("SIGKILL");
  assert.equal(String((await once(later.stdout, "data"))[0]).trim(), "later");
});
