// Copies the tracked source of the current milestone into versions/<id>.
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

// What a version needs to build and test itself.
const SOURCE = [
  "crates",
  "eval",
  "fixtures",
  "web",
  "Cargo.toml",
  "Cargo.lock",
  "rust-toolchain.toml",
  "version.json",
];

process.chdir(join(import.meta.dirname, ".."));
const git = (...args) => execFileSync("git", args, { encoding: "utf8" });

const { id } = JSON.parse(readFileSync("version.json", "utf8"));
if (!/^m\d+$/.test(id)) throw new Error(`version.json has a bad id: ${id}`);
const target = join("versions", id);
if (existsSync(target)) throw new Error(`${target} exists. Frozen versions are not overwritten.`);
if (git("status", "--porcelain", "--", ...SOURCE)) {
  throw new Error("Commit your changes first, so the copy matches a commit.");
}

const files = git("ls-files", "-z", "--", ...SOURCE).split("\0").filter(Boolean);
for (const file of files) cpSync(file, join(target, file));
console.log(`Copied ${files.length} files to ${target}`);
