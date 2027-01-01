import { test } from "node:test";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { check, complete, format } from "./editor.js";
import { equivalent } from "../dist/language.js";
const schema = {
  labels: [
    { name: "Team", properties: ["name"], types: { name: "STRING" } },
    { name: "Job", properties: ["status"] },
  ],
  relationships: [{ name: "OWNS", properties: ["since"] }],
  procedures: [
    {
      name: "app.open",
      signature: "app.open() :: (ticket :: INTEGER, state :: STRING)",
      description: "Open tickets",
    },
  ],
};
const options = (text) => complete(text, text.length, schema).options;
const labels = (text) => options(text).map((o) => o.label);

// Match the native front end on declarations, quoted hints and error classes.
test("native dialect corpus through WASM", () => {
  for (const entry of readFileSync(
    new URL("../tests/dialect.tsv", import.meta.url),
    "utf8",
  )
    .trimEnd()
    .split(/\r?\n/)) {
    const [expected, text] = entry.split("\t");
    const result = check(text);
    const actual = result.diagnostics.some((d) => d.severity === "error")
      ? "syntax"
      : result.diagnostics.length
        ? "semantic"
        : "valid";
    assert.equal(actual, expected, text);
    if (actual === "valid") assert.ok(equivalent(text, format(text)), text);
  }
  assert.deepEqual(
    labels("MATCH (return:Team) WITH return AS match RETURN match."),
    ["name"],
  );
  assert.equal(
    format("match (return:Team) return return.order as label"),
    "MATCH (return:Team)\nRETURN return.order AS label",
  );
});

// Projection and UNION boundaries must follow the engine even on unfinished input.
test("AST scope follows projected aliases and branch boundaries", () => {
  const withAlias =
    "MATCH (a:Team)-[r:OWNS]->(j:Job) WITH a AS t, r AS owns RETURN ";
  assert.deepEqual(labels(withAlias + "t."), ["name"]);
  assert.deepEqual(labels(withAlias + "owns."), ["since"]);
  assert.deepEqual(labels(withAlias + "a."), []);
  assert.deepEqual(
    labels("MATCH (a:Team) RETURN a UNION MATCH (a:Job) RETURN a."),
    ["status"],
  );
  assert.deepEqual(labels("MATCH (n:Team) WHERE text_match(n."), ["name"]);
  assert.equal(options("MATCH (a:Team) RETURN a.")[0].detail, "STRING");
  assert.deepEqual(labels("MATCH (a:Team) SET a."), ["name"]);
});

// Names in strings or comments cannot bind variables or trigger completion.
test("quoted identifiers, comments and UTF-16 source offsets", () => {
  assert.deepEqual(labels("RETURN 'MATCH (n:Job) RETURN n."), []);
  assert.deepEqual(labels("MATCH (a:Team) // a."), []);
  const text = "WITH '🚀' AS x MATCH (`return`:Team) RETURN missing";
  const { diagnostics } = check(text);
  assert.equal(diagnostics[0].from, text.indexOf("missing"));
  assert.equal(diagnostics[0].to, text.length);
  assert.deepEqual(labels("MATCH (`return`:Team) RETURN `return`."), ["name"]);
  assert.throws(() => check("RETURN " + "(".repeat(200)), /nesting/);
});

// A host can register new procedures. Absence from the editor catalog is not an error.
test("CALL and YIELD use the current database catalog", () => {
  assert.deepEqual(labels("CALL app."), ["app.open"]);
  assert.deepEqual(labels("CALL app.open() YIELD "), ["ticket", "state"]);
  assert.deepEqual(
    check("CALL other.dynamic() YIELD id AS n RETURN n").diagnostics,
    [],
  );
  assert.ok(labels("CALL other.dynamic() YIELD id AS n RETURN ").includes("n"));
});

// The formatter must not rewrite quoted values, comments, hints or opaque extension payloads.
test("dialect formats preserve the typed AST and are idempotent", () => {
  for (const query of [
    "match (n:Team) where text_match(n.name, 'return') return recordVersion(n)",
    "/*+ vector_consistency('exact') */ match (n) return vector_similarity(n.v,$v)",
    "show sessions",
    "create text index i on :Team(name)",
    "create vector index ix on :Doc(embedding) SHARDED BY CENTROID(8)",
    "match (n) // keep me\nreturn n",
  ]) {
    const formatted = format(query);
    assert.ok(equivalent(query, formatted), query);
    assert.equal(format(formatted), formatted);
  }
  assert.throws(() => format("MATCH (n"), /expected/);
  assert.equal(
    format("profile match (n) return n"),
    "PROFILE\nMATCH (n)\nRETURN n",
  );
});

// Use the evaluator's actual spelling, including mixed-case names and custom DDL.
test("functions and DDL come from the dialect", () => {
  const names = labels("RETURN ");
  for (const name of [
    "recordVersion",
    "text_match",
    "vector_similarity",
    "hybrid_score",
  ])
    assert.ok(names.includes(name), name);
  assert.ok(labels("SHOW ").includes("SESSIONS"));
  assert.ok(labels("CREATE ").includes("INDEX"));
  assert.ok(labels("CREATE ").includes("VECTOR INDEX"));
  assert.ok(labels("CREATE ").includes("ROLE"));
});
