import { execFileSync } from "node:child_process";

// Resolve the web crate's direct dependency even if a tool uses a different version.
const { packages, resolve } = JSON.parse(
  execFileSync("cargo", [
    "metadata",
    "--locked",
    "--format-version",
    "1",
    "--manifest-path",
    "web/Cargo.toml",
    "--filter-platform",
    "wasm32-unknown-unknown",
  ], { encoding: "utf8" }),
);
const web = resolve.nodes.find((node) => node.id === resolve.root);
const binding = web.deps.find((dep) => dep.name === "wasm_bindgen");
const pkg = packages.find((entry) => entry.id === binding?.pkg);
if (!pkg) throw Error("The web crate has no locked wasm-bindgen dependency");

execFileSync("cargo", [
  "install", "--locked", "wasm-bindgen-cli", "--version", "=" + pkg.version,
], { stdio: "inherit" });
