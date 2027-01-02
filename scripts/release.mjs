#!/usr/bin/env node
// Cuts a release from the entries waiting in changes/ (docs/RELEASING.md).
//   node scripts/release.mjs            check, commit, tag, push and publish the next version
//   node scripts/release.mjs --dry-run  print the next version and its notes, and change nothing
//   node scripts/release.mjs --check    fail if a file in changes/ is not an entry
import { execFileSync, spawnSync } from "node:child_process";
import { readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const MARKER = "<!-- releases -->";
const CRATES = ["sim", "sim-wasm"];
const BREAKING = "- Breaking: ";

/** The bullets of one entry file, each with its wrapped lines. Throws if it holds anything else. */
export function bullets(name, text) {
  const found = [];
  for (const line of text.trimEnd().split("\n")) {
    if (/^- \S/.test(line)) found.push(line);
    else if (/^ {2}\S/.test(line) && found.length > 0) found[found.length - 1] += `\n${line}`;
    else throw new Error(`changes/${name}: only "- " bullets and their indented lines, not "${line}"`);
  }
  return found;
}

/** Every waiting bullet, the breaking ones first. */
export function waiting(root) {
  const all = readdirSync(join(root, "changes"))
    .filter((name) => name !== "README.md" && !name.startsWith("."))
    .sort()
    .flatMap((name) => {
      if (!/^[a-z0-9]+(-[a-z0-9]+)*\.md$/.test(name))
        throw new Error(`changes/${name}: name it in lowercase with hyphens, ending in .md`);
      return bullets(name, readFileSync(join(root, "changes", name), "utf8"));
    });
  const breaks = (bullet) => bullet.startsWith(BREAKING);
  return [...all.filter(breaks), ...all.filter((bullet) => !breaks(bullet))];
}

/** Breaking raises the middle number before 1.0.0 and the first from then on; the rest one lower. */
export function nextVersion(version, entries) {
  const [major, minor, patch] = version.split(".").map(Number);
  const breaking = entries.some((entry) => entry.startsWith(BREAKING));
  if (major === 0) return breaking ? `0.${minor + 1}.0` : `0.${minor}.${patch + 1}`;
  return breaking ? `${major + 1}.0.0` : `${major}.${minor + 1}.0`;
}

function replaceOnce(text, from, to, path) {
  if (text.split(from).length !== 2) throw new Error(`${path}: expected "${from}" exactly once`);
  return text.replace(from, () => to);
}

export function currentVersion(root) {
  const found = /^version = "(\d+\.\d+\.\d+)"$/m.exec(readFileSync(join(root, "Cargo.toml"), "utf8"));
  if (!found) throw new Error("Cargo.toml: no workspace version");
  return found[1];
}

/** Sets the version, moves the entries to CHANGELOG.md and deletes their files. */
export function cut(root, day) {
  const entries = waiting(root);
  const from = currentVersion(root);
  const version = nextVersion(from, entries);
  const notes = entries.join("\n");
  const edit = (path, pairs) => {
    let text = readFileSync(join(root, path), "utf8");
    for (const [a, b] of pairs) text = replaceOnce(text, a, b, path);
    return () => writeFileSync(join(root, path), text);
  };
  // Work every file out before writing any, so a mistake leaves them all as they were.
  const writes = [
    edit("Cargo.toml", [[`\nversion = "${from}"\n`, `\nversion = "${version}"\n`]]),
    edit(
      "Cargo.lock",
      CRATES.map((c) => [`name = "${c}"\nversion = "${from}"`, `name = "${c}"\nversion = "${version}"`]),
    ),
    edit("CHANGELOG.md", [[MARKER, `${MARKER}\n\n## [${version}] - ${day}\n\n${notes}`]]),
  ];
  for (const write of writes) write();
  for (const name of readdirSync(join(root, "changes")))
    if (name !== "README.md") rmSync(join(root, "changes", name));
  return { version, notes };
}

/** What CHANGELOG.md says of a released version. */
export function notesOf(changelog, version) {
  const start = changelog.indexOf(`## [${version}]`);
  if (start < 0) throw new Error(`CHANGELOG.md has no ${version}`);
  const body = changelog.slice(changelog.indexOf("\n", start) + 1);
  const end = body.search(/^## /m);
  return (end < 0 ? body : body.slice(0, end)).trim();
}

function release(root) {
  const run = (command, ...args) =>
    execFileSync(command, args, { cwd: root, encoding: "utf8" }).trim();
  const publish = (version) => {
    const build = `https://github.com/isaaclyon/greenfield/blob/v${version}/README.md#get-started`;
    const notes = `To play, [build it from source](${build}).\n\n${notesOf(readFileSync(join(root, "CHANGELOG.md"), "utf8"), version)}\n`;
    const early = version.startsWith("0.") ? ["--prerelease", "--latest=false"] : [];
    execFileSync(
      "gh",
      ["release", "create", `v${version}`, "--verify-tag", ...early, "--title", `Greenfield ${version}`, "--notes-file", "-"],
      { cwd: root, input: notes, stdio: ["pipe", "inherit", "inherit"] },
    );
  };

  if (run("git", "status", "--porcelain")) throw new Error("Commit or put away your changes first.");
  run("git", "fetch", "--quiet", "--tags", "origin", "main");
  const head = run("git", "rev-parse", "HEAD");
  if (head !== run("git", "rev-parse", "origin/main"))
    throw new Error("Release from the newest main: this checkout is not at origin/main.");

  // A release whose last step failed is on main and tagged, but not published.
  const last = currentVersion(root);
  const released = JSON.parse(run("gh", "release", "list", "--limit", "100", "--json", "tagName"));
  if (run("git", "tag", "--list", `v${last}`) && !released.some((r) => r.tagName === `v${last}`))
    publish(last);

  if (waiting(root).length === 0) return console.log("Nothing to release: changes/ is empty.");

  const now = new Date();
  const day = [now.getFullYear(), now.getMonth() + 1, now.getDate()]
    .map((n) => String(n).padStart(2, "0"))
    .join("-");
  let tag;
  try {
    const { version } = cut(root, day);
    tag = `v${version}`;
    // In a worktree inside the repo, Cargo joins both checkouts' `runner` lists and finds no such
    // command; this replaces the joined list.
    const env = { ...process.env, CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER: `${root}/scripts/queue test` };
    execFileSync("npm", ["ci"], { cwd: join(root, "web"), stdio: "inherit" });
    execFileSync("scripts/check.sh", { cwd: root, env, stdio: "inherit" });
    run("git", "add", "--all", "Cargo.toml", "Cargo.lock", "CHANGELOG.md", "changes");
    run("git", "commit", "--quiet", "--message", `Release ${tag}`);
    run("git", "tag", "--annotate", tag, "--message", `Greenfield ${version}`);
    run("git", "push", "--quiet", "--atomic", "origin", "HEAD:refs/heads/main", `refs/tags/${tag}`);
  } catch (error) {
    // The checkout was clean at `head`, so this undoes only what was done above.
    spawnSync("git", ["tag", "--delete", tag ?? ""], { cwd: root, stdio: "ignore" });
    run("git", "reset", "--hard", "--quiet", head);
    throw new Error(`Released nothing and put the files back. ${error.message}`);
  }
  publish(tag.slice(1));
  console.log(`Released ${tag}.`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const [flag] = process.argv.slice(2);
  try {
    if (flag === undefined) release(root);
    else if (flag === "--check") waiting(root);
    else if (flag === "--dry-run") {
      const entries = waiting(root);
      if (entries.length === 0) console.log("Nothing to release: changes/ is empty.");
      else console.log(`v${nextVersion(currentVersion(root), entries)}\n\n${entries.join("\n")}`);
    } else throw new Error(`Unknown option ${flag}`);
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
