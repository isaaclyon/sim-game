import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { bullets, cut, nextVersion, notesOf, waiting } from "./release.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/** A folder with the real version files and changelog, and these entries. */
function repo(t, entries) {
  const root = mkdtempSync(join(tmpdir(), "release-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const path of ["Cargo.toml", "Cargo.lock", "CHANGELOG.md", "changes/README.md"])
    cpSync(join(ROOT, path), join(root, path));
  for (const [name, text] of Object.entries(entries)) writeFileSync(join(root, "changes", name), text);
  return root;
}
const read = (root, path) => readFileSync(join(root, path), "utf8");

test("the entries waiting in this repo can be released", () => {
  waiting(ROOT);
});

test("an entry holds bullets and their wrapped lines only", () => {
  assert.deepEqual(bullets("a.md", "- One\n  more.\n- Two.\n"), ["- One\n  more.", "- Two."]);
  for (const text of ["", "# Heading\n", "- One\n\n- Two\n", "  wrapped first\n", "- One\nunindented\n"])
    assert.throws(() => bullets("a.md", text), /changes\/a\.md/);
});

test("only a breaking entry raises the higher number", () => {
  assert.equal(nextVersion("0.3.2", ["- New."]), "0.3.3");
  assert.equal(nextVersion("0.3.2", ["- New.", "- Breaking: old."]), "0.4.0");
  assert.equal(nextVersion("1.4.2", ["- New."]), "1.5.0");
  assert.equal(nextVersion("1.4.2", ["- Breaking: old."]), "2.0.0");
});

test("a release moves the entries to the changelog, breaking ones first", (t) => {
  const root = repo(t, { "a-tram.md": "- Trams cost $& now.\n", "b-saves.md": "- Breaking: old towns.\n" });
  const before = read(root, "CHANGELOG.md");
  const { version, notes } = cut(root, "2027-01-08");
  assert.equal(notes, "- Breaking: old towns.\n- Trams cost $& now.");
  const after = read(root, "CHANGELOG.md");
  assert.ok(after.includes(`<!-- releases -->\n\n## [${version}] - 2027-01-08\n\n${notes}\n\n## [`));
  assert.equal(after.length - before.length, `\n\n## [${version}] - 2027-01-08\n\n${notes}`.length);
  assert.equal(notesOf(after, version), notes);
  assert.ok(read(root, "Cargo.toml").includes(`\nversion = "${version}"\n`));
  assert.equal(read(root, "Cargo.lock").split(`"\nversion = "${version}"`).length, 3);
  assert.ok(existsSync(join(root, "changes/README.md")));
  assert.deepEqual(waiting(root), []);
});

test("an entry with a bad name or text stops the release before it writes", (t) => {
  for (const entries of [{ "Bad Name.md": "- One.\n" }, { "a.md": "No bullet.\n" }]) {
    const root = repo(t, entries);
    const before = read(root, "CHANGELOG.md");
    assert.throws(() => cut(root, "2027-01-08"), /changes\//);
    assert.equal(read(root, "CHANGELOG.md"), before);
  }
});

/** A clone of a bare origin with stand-ins for npm, gh and the checks. */
function clone(t, { check = "exit 0" } = {}) {
  const work = mkdtempSync(join(tmpdir(), "release-git-"));
  t.after(() => rmSync(work, { recursive: true, force: true }));
  const root = join(work, "clone");
  const bin = join(work, "bin");
  // No hooks or settings of the person running the tests.
  const env = { HOME: work, GIT_CONFIG_NOSYSTEM: "1", PATH: `${bin}:${dirname(process.execPath)}:${process.env.PATH}` };
  const run = (command, ...args) => execFileSync(command, args, { cwd: root, env, encoding: "utf8", stdio: "pipe" }).trim();
  const script = (path, body) => writeFileSync(path, `#!/bin/sh\n${body}\n`, { mode: 0o755 });
  for (const dir of ["scripts", "web", "changes"]) mkdirSync(join(root, dir), { recursive: true });
  mkdirSync(bin);
  for (const path of ["Cargo.toml", "Cargo.lock", "CHANGELOG.md", "changes/README.md", "scripts/release.mjs"])
    cpSync(join(ROOT, path), join(root, path));
  writeFileSync(join(root, "web/keep"), "");
  writeFileSync(join(root, "changes/a.md"), "- Breaking: a change.\n");
  script(join(root, "scripts/check.sh"), check);
  script(join(bin, "npm"), "exit 0");
  script(join(bin, "gh"), `if [ "$2" = list ]; then echo '[]'; else echo "$@" >> ${work}/gh; cat >> ${work}/gh; fi`);
  writeFileSync(join(work, ".gitconfig"), "[user]\nname = Test\nemail = test@example.com\n");
  run("git", "init", "--quiet", "--bare", "--initial-branch=main", "../origin.git");
  run("git", "init", "--quiet", "--initial-branch=main");
  run("git", "remote", "add", "origin", "../origin.git");
  run("git", "add", ".");
  run("git", "commit", "--quiet", "--message", "Start");
  run("git", "push", "--quiet", "origin", "main");
  return { work, run, release: () => run(process.execPath, "scripts/release.mjs") };
}

test("a release is committed, tagged, pushed and published", (t) => {
  const { work, run, release } = clone(t);
  const tag = /Released (v\S+)\./.exec(release())[1];
  assert.equal(run("git", "ls-remote", "origin", "refs/heads/main").split("\t")[0], run("git", "rev-parse", "HEAD"));
  assert.equal(run("git", "rev-parse", `${tag}^{commit}`), run("git", "rev-parse", "HEAD"));
  assert.ok(run("git", "ls-remote", "origin", `refs/tags/${tag}`));
  assert.match(readFileSync(join(work, "gh"), "utf8"), /release create v[\s\S]*- Breaking: a change\./);
  assert.equal(run("git", "status", "--porcelain"), "");
});

test("failing checks release nothing and put the files back", (t) => {
  const { work, run, release } = clone(t, { check: "exit 1" });
  const head = run("git", "rev-parse", "HEAD");
  assert.throws(release, /Released nothing/);
  assert.equal(run("git", "rev-parse", "HEAD"), head);
  assert.equal(run("git", "status", "--porcelain"), "");
  assert.equal(run("git", "tag"), "");
  assert.ok(!existsSync(join(work, "gh")));
});

test("main moving during the checks releases nothing", (t) => {
  const move = `cd .. && git clone --quiet origin.git other && cd other && git commit --quiet --allow-empty -m Other && git push --quiet origin main`;
  const { run, release } = clone(t, { check: move });
  assert.throws(release, /Released nothing/);
  assert.equal(run("git", "tag"), "");
  assert.equal(run("git", "ls-remote", "--tags", "origin"), "");
  assert.equal(run("git", "status", "--porcelain"), "");
});
