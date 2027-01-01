import { execFileSync } from "node:child_process";
import { copyFileSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { homedir } from "node:os";

const paths = new Set([
  homedir(),
  process.cwd(),
  execFileSync("rustc", ["--print", "sysroot"], { encoding: "utf8" }).trim(),
]);
const remap = Array.from(paths, (path) => "--remap-path-prefix=" + path + "=.");
const run = (bin, args) =>
  execFileSync(bin, args, {
    stdio: "inherit",
    env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: remap.join("\x1f") },
  });
run("cargo", [
  "build",
  "--manifest-path",
  "web/Cargo.toml",
  "--locked",
  "--target",
  "wasm32-unknown-unknown",
  "--target-dir",
  "web/target",
  "--profile",
  "web",
]);
mkdirSync("dist", { recursive: true });
run("wasm-bindgen", [
  "web/target/wasm32-unknown-unknown/web/coordinode_cypher_web.wasm",
  "--target",
  "web",
  "--omit-default-module-path",
  "--out-dir",
  "web/target",
  "--out-name",
  "language",
]);
const binary = readFileSync("web/target/language_bg.wasm");
const glue = readFileSync("web/target/language.js", "utf8");
for (const path of paths) {
  if (binary.includes(path) || glue.includes(path))
    throw Error("Build path in WASM output");
}

// Keep the dependency notices with the worker even when a bundler inlines it.
const args = ["--manifest-path", "web/Cargo.toml", "--locked", "--offline"];
const target = "wasm32-unknown-unknown";
const metadata = JSON.parse(
  execFileSync("cargo", [
    "metadata",
    ...args,
    "--filter-platform",
    target,
    "--format-version",
    "1",
  ]),
);
const linked = new Set(
  execFileSync(
    "cargo",
    [
      "tree",
      ...args,
      "--target",
      target,
      "-e",
      "normal,no-proc-macro",
      "--prefix",
      "none",
      "--format",
      "{p}",
      "--no-dedupe",
    ],
    { encoding: "utf8" },
  ).split("\n"),
);
const notices = [
  readFileSync("NOTICE", "utf8"),
  readFileSync("LICENSE", "utf8"),
];
for (const pkg of metadata.packages) {
  const name = pkg.name + " v" + pkg.version;
  if (!pkg.source || !linked.has(name)) continue;
  if (!pkg.license.split(/\W+/).includes("MIT"))
    throw Error("Review license of " + name);
  notices.push(
    name,
    readFileSync(join(dirname(pkg.manifest_path), "LICENSE-MIT"), "utf8"),
  );
  if (pkg.license.includes("Unicode-3.0")) {
    notices.push(
      readFileSync(join(dirname(pkg.manifest_path), "LICENSE-UNICODE"), "utf8"),
    );
  }
}
writeFileSync("dist/NOTICE", notices.join("\n\n"));
const grammar = readFileSync("src/cypher/cypher.pest", "utf8");
const keywords = [...grammar.matchAll(/^kw_(\w+)\s*=\s*@\{\s*\^"([^"]+)"/gm)];
const words = Object.fromEntries(
  keywords.map(([, rule, name]) => [rule, name.toUpperCase()]),
);
// Top-level starts come from the same ordered rules as the PEG. Expand
// optional keywords, including CREATE [UNIQUE] [SPARSE] INDEX.
const starts = new Set();
const rules = new Map(
  [...grammar.matchAll(/^(\w+)\s*=\s*\{([^}]*)\}/gm)].map(([, name, body]) => [
    name,
    body.trim(),
  ]),
);
for (const name of rules
  .get("clause")
  .split("|")
  .map((s) => s.trim())) {
  const tokens = rules.get(name)?.split("~") ?? [];
  let choices = [""];
  for (const token of tokens) {
    const part = token.trim();
    const optional = part.endsWith("?");
    const rule = optional ? part.slice(0, -1) : part;
    const keyword = rule.startsWith("kw_")
      ? rule
      : rules.get(rule)?.match(/^kw_\w+/)?.[0];
    const word = keyword && words[keyword.slice(3)];
    if (!word) break;
    const expanded = choices.map((prefix) => (prefix + " " + word).trim());
    choices = optional ? [...choices, ...expanded] : expanded;
    if (rule !== keyword) break;
  }
  for (const start of choices) if (start) starts.add(start);
}
const clauses = [...starts];
if (!clauses.includes("MATCH") || !clauses.includes("SHOW SESSIONS"))
  throw Error("Missing clause vocabulary");
writeFileSync(
  "dist/language.js",
  glue +
    "\ninitSync({module:Uint8Array.from(atob('" +
    binary.toString("base64") +
    "'),ch=>ch.charCodeAt(0))});\nexport const clauses=" +
    JSON.stringify(clauses) +
    ";\n",
);

// Package the version of the parser actually linked into the editor.
const web = metadata.resolve.nodes.find(
  (node) => node.id === metadata.resolve.root,
);
const parser = web.deps.find((dep) => dep.name === "coordinode_cypher");
const crate = metadata.packages.find((pkg) => pkg.id === parser?.pkg);
if (!crate || crate.name !== "coordinode-cypher")
  throw Error("Missing parser dependency in the editor build");

const { name, description, license, repository, type, files, exports } =
  JSON.parse(readFileSync("package.json", "utf8"));
const output = "web/target/npm";
for (const file of files) {
  const destination = join(output, file);
  mkdirSync(dirname(destination), { recursive: true });
  copyFileSync(file, destination);
}
const manifest = {
  name,
  version: crate.version,
  description,
  license,
  repository,
  type,
  files,
  exports,
};
writeFileSync(
  join(output, "package.json"),
  JSON.stringify(manifest, null, 2) + "\n",
);
