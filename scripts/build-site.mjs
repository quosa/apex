// Builds the GitHub Pages site into dist/: every frozen version, the current
// work under next/, and an index page.
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..");
const dist = join(root, "dist");
const versionsDir = join(root, "versions");
const number = (id) => Number(id.slice(1));

const frozen = existsSync(versionsDir)
  ? readdirSync(versionsDir).sort((a, b) => number(b) - number(a))
  : [];

rmSync(dist, { recursive: true, force: true });
mkdirSync(dist);

function build(source, path) {
  console.log(`\n== ${path}/`);
  const run = (...args) =>
    execFileSync("npm", args, {
      cwd: join(source, "web"),
      stdio: "inherit",
      env: { ...process.env, APEX_TOOLS_DIR: join(root, "target/tools") },
    });
  run("ci", "--no-audit", "--no-fund");
  run("run", "build");
  cpSync(join(source, "web/dist"), join(dist, path), { recursive: true });
  return { path, ...JSON.parse(readFileSync(join(source, "version.json"), "utf8")) };
}

const versions = frozen.map((id) => build(join(versionsDir, id), id));
build(root, "next");

const escape = (text) => text.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
const items = versions.map(
  (v) => `
      <li><a href="./${v.path}/">
        <span class="number">${number(v.id)}</span>
        <span><strong>${escape(v.title)}</strong><br />${escape(v.summary)}</span>
      </a></li>`,
);

writeFileSync(
  join(dist, "index.html"),
  `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
    <title>Apex</title>
    <style>
      :root { color-scheme: dark; font-family: system-ui, sans-serif; background: #14181c; color: #eef2f4; }
      body { max-width: 36rem; margin: 0 auto; padding: 3rem max(1.25rem, env(safe-area-inset-left)); line-height: 1.45; }
      h1 { margin: 0; font-size: 2.5rem; }
      ol { list-style: none; margin: 2rem 0; padding: 0; }
      li a { display: flex; gap: 1.25rem; align-items: center; padding: 1rem 0; border-top: 1px solid #333b42; color: inherit; text-decoration: none; }
      li a:hover strong { text-decoration: underline; }
      a:focus-visible { outline: 2px solid #ffc83d; outline-offset: 2px; }
      .number { flex: none; width: 2.5rem; font-size: 1.75rem; font-weight: 700; color: #ffc83d; text-align: center; }
      p a { color: #ffc83d; }
    </style>
  </head>
  <body>
    <h1>Apex</h1>
    <p>A top-down racing game whose cars learn to drive. Each step of the project stays playable here, newest first.</p>
    <ol>${items.join("")}
    </ol>
    <p><a href="./next/">Unfinished work</a> · <a href="https://github.com/quosa/apex">Source code</a></p>
  </body>
</html>
`,
);
console.log(`\nSite written to ${dist}`);
