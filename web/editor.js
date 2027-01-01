import { catalog, clauses, equivalent, inspect } from "../dist/language.js";

const functions = JSON.parse(catalog());
const keywords = [
  ...clauses,
  "EXPLAIN",
  "PROFILE",
  "ORDER BY",
  "LIMIT",
  "SKIP",
  "UNION",
  "UNION ALL",
  "AS",
  "DISTINCT",
  "AND",
  "OR",
  "NOT",
  "IS NULL",
  "ON CREATE SET",
  "ON MATCH SET",
].map((label) => ({ label, type: "keyword" }));
const quote = (name) =>
  String.fromCharCode(96) + name + String.fromCharCode(96);
const plain = (name) =>
  name.startsWith(String.fromCharCode(96)) ? name.slice(1, -1) : name;
const closing = { "(": ")", "[": "]", "{": "}" };

// Bound incomplete input before entering the recursive PEG. Keep comments,
// string contents and quoted names out of delimiter recovery.
function scan(text) {
  if (text.length > 32768)
    throw Error("Editor analysis is limited to 32768 UTF-16 units");
  const stack = [];
  let quoted = "",
    start = 0,
    tokens = 0;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i],
      pair = text.slice(i, i + 2);
    if (quoted) {
      if (quoted === "//") {
        if (ch === "\n") quoted = "";
      } else if (quoted === "/*") {
        if (pair === "*/") {
          i++;
          quoted = "";
        }
      } else if (ch === quoted) quoted = "";
      else if (ch === "\\" && quoted.charCodeAt(0) !== 96) i++;
      continue;
    }
    if (pair === "//" || pair === "/*") {
      start = i;
      quoted = pair;
      i++;
      continue;
    }
    if (ch === "'" || ch === '"' || ch.charCodeAt(0) === 96) {
      start = i;
      quoted = ch;
      continue;
    }
    if (Object.hasOwn(closing, ch)) stack.push(closing[ch]);
    else if (ch === stack.at(-1)) stack.pop();
    if (!/\s/.test(ch) && (!/\w/.test(ch) || !i || !/\w/.test(text[i - 1])))
      tokens++;
    if (stack.length > 32 || tokens > 2048)
      throw Error("Query exceeds the editor nesting or token limit");
  }
  return { quoted, start, stack };
}

// Rust spans are UTF-8 bytes. CodeMirror offsets count UTF-16 code units.
function document(text) {
  scan(text);
  const head = text.match(/^\s*(?:EXPLAIN|PROFILE)\s+/i)?.[0] ?? "";
  const body = text.slice(head.length);
  const offsets = [];
  let unit = head.length,
    byte = 0;
  for (const char of body) {
    offsets[byte] = unit;
    unit += char.length;
    const point = char.codePointAt(0);
    byte += point < 128 ? 1 : point < 2048 ? 2 : point < 65536 ? 3 : 4;
  }
  offsets[byte] = unit;
  const result = JSON.parse(inspect(body));
  if (result.error) {
    const from = offsets[result.start],
      to = offsets[result.end];
    return { error: result.error, from, to, head };
  }
  const spans = result.spans.map(([rule, a, b]) => ({
    rule,
    from: offsets[a],
    to: offsets[b],
  }));
  return { ...result, spans, head };
}

function index(text, spans) {
  const symbols = [],
    active = new Map(),
    unresolved = [],
    owners = new Map();
  const parents = [];
  let projection, branch;
  for (const span of spans) {
    const { rule, from, to } = span;
    while (parents.length && parents.at(-1).to <= from) parents.pop();
    const parent = parents.at(-1);
    if (projection && from >= projection.end) {
      if (projection.replace && !projection.star) active.clear();
      for (const [name, value] of projection.next) active.set(name, value);
      projection = undefined;
    }
    if (rule === "union_branch") {
      active.clear();
      branch = from;
    }
    if (rule === "return_items")
      projection = {
        replace: parent?.rule === "with_clause",
        end: to,
        next: new Map(),
      };
    if (rule === "star" && parent?.rule === "return_item" && projection)
      projection.star = true;
    if (rule === "identifier" || rule === "symbolic_name") {
      const raw = text.slice(from, to),
        name = plain(raw);
      const role = parent?.rule;
      const item = parents.findLast((p) => p.rule === "return_item");
      const pattern = parents.findLast((p) =>
        ["node_pattern", "rel_detail"].includes(p.rule),
      );
      const reference =
        role === "property_or_variable" ||
        role === "set_property_item" ||
        role === "remove_property_item";
      if (
        role === "variable" ||
        role === "alias" ||
        role === "unwind_clause" ||
        role === "yield_item" ||
        role === "path_assign"
      ) {
        const projected = role === "alias" && item && projection;
        const entry = {
          variable: raw,
          definitionPosition: from,
          types: [],
          references: [from],
          edge: pattern?.rule === "rel_detail",
          branch,
        };
        if (pattern) owners.set(pattern, entry);
        if (projected && item.source) {
          entry.types = item.source.types;
          entry.edge = item.source.edge;
        }
        if (projected) projection.next.set(name, entry);
        else active.set(name, entry);
        symbols.push(entry);
      } else if (role === "label_list" || role === "rel_type_list") {
        owners.get(pattern)?.types.push(name);
      } else if (reference && from === parent.from) {
        const bound = active.get(name);
        if (bound) {
          bound.references.push(from);
          if (
            item &&
            projection &&
            from === item.from &&
            !text.slice(to, parent.to).trim()
          ) {
            item.source = bound;
            projection.next.set(name, bound);
          }
        } else unresolved.push({ name, from, to });
      }
    }
    parents.push(span);
  }
  return { symbols, unresolved };
}

export function check(text) {
  const doc = document(text);
  if (doc.error)
    return {
      symbols: [],
      diagnostics: [
        {
          from: doc.from,
          to: doc.to,
          message: doc.error,
          severity: "error",
          source: "CoordiNode",
        },
      ],
    };
  const { symbols, unresolved } = index(text, doc.spans);
  const diagnostics = doc.diagnostics.map((message) => {
    const i = unresolved.findIndex((u) => message.includes(quote(u.name)));
    const ref = i >= 0 ? unresolved.splice(i, 1)[0] : undefined;
    return {
      from: ref?.from ?? doc.head.length,
      to: ref?.to ?? text.length,
      message,
      severity: "warning",
      source: "CoordiNode",
    };
  });
  return { symbols, diagnostics };
}

export function format(text) {
  if (!text.trim()) return text;
  const doc = document(text);
  if (doc.error) throw Error(doc.error);
  const breaks = new Set([
    "clause",
    "where_inline",
    "order_by_part",
    "skip_part",
    "limit_part",
    "union_branch",
  ]);
  let out = doc.head.trim().toUpperCase(),
    cursor = doc.head.length;
  const starts = new Set();
  for (const { rule, from, to } of doc.spans) {
    if (breaks.has(rule)) starts.add(from);
    if (!rule.startsWith("kw_") || from < cursor) continue;
    const between = text.slice(cursor, from);
    out += between;
    if (starts.has(from) && out.trim().length) out = out.trimEnd() + "\n";
    else if (out && !between && cursor === doc.head.length) out += " ";
    out += text.slice(from, to).toUpperCase();
    cursor = to;
  }
  const result = (out + text.slice(cursor)).trim();
  const body = result.slice(
    result.match(/^(?:PROFILE|EXPLAIN)\s+/i)?.[0].length ?? 0,
  );
  if (!equivalent(text.slice(doc.head.length), body))
    throw Error("Formatting would change the Cypher syntax tree");
  return result;
}

function fields(entries, labels) {
  const found = new Map();
  for (const entry of entries) {
    if (labels.length && !labels.includes(entry.name)) continue;
    for (const label of entry.properties)
      found.set(label, {
        label,
        apply: quote(label),
        type: "property",
        detail: entry.types?.[label],
      });
  }
  return Array.from(found.values());
}

export function complete(text, pos, schema) {
  const input = text.slice(0, pos);
  const { quoted, stack } = scan(input);
  if (quoted) return { from: pos, options: [] };
  const from = pos - (input.match(/\w+$/)?.[0].length ?? 0);
  const prefix = text.slice(0, from);
  const call = prefix.match(/\bCALL\s+((?:\w+\.)*)$/i);
  if (call) {
    const options = (schema.procedures ?? [])
      .filter((p) => p.name.startsWith(call[1]))
      .map((p) => ({
        label: p.name,
        detail: p.signature,
        info: p.description,
        type: "function",
      }));
    return { from: from - call[1].length, options };
  }
  const yieldCall = prefix.match(
    /\bCALL\s+([\w.]+)\s*\([^)]*\)\s+YIELD\s+(?:\w+\s*,\s*)*$/i,
  );
  if (yieldCall) {
    const signature = schema.procedures?.find(
      (p) => p.name === yieldCall[1],
    )?.signature;
    const outputs = signature?.split(/\)\s*::\s*\(/)[1];
    if (outputs)
      return {
        from,
        options: [...outputs.matchAll(/(\w+)\s*::\s*([^,)]+)/g)].map(
          ([, label, detail]) => ({ label, detail, type: "variable" }),
        ),
      };
  }
  const next = prefix.trimEnd().at(-1);
  if (next === ":" || next === "|") {
    const edge = stack.at(-1) === "]";
    const entries = edge ? schema.relationships : schema.labels;
    return {
      from,
      options: entries.map((e) => ({
        label: e.name,
        apply: quote(e.name),
        type: edge ? "interface" : "class",
      })),
    };
  }
  // Recover the missing expression at the caret and close unfinished calls.
  // Never send the repaired text to the database.
  const end = stack.reverse().join("");
  let probe = prefix + "__cursor" + end;
  let doc = document(probe);
  if (doc.error && next === "." && doc.error.includes("expected")) {
    // A SET target is only an expression once its assignment is complete.
    probe = prefix + "__cursor = null" + end;
    doc = document(probe);
  }
  if (doc.error && next !== ".") doc = document(prefix + end);
  if (next === ".") {
    if (doc.error) return { from, options: [] };
    const owner = doc.spans.findLast(
      (s) =>
        [
          "property_or_variable",
          "set_property_item",
          "remove_property_item",
        ].includes(s.rule) &&
        s.from < from &&
        s.to > from,
    );
    if (!owner) return { from, options: [] };
    const key = doc.spans.find(
      (s) => s.rule === "identifier" && s.from === owner.from,
    );
    if (!key) return { from, options: [] };
    const variable = plain(probe.slice(key.from, key.to));
    if (!Object.hasOwn(doc.bindings, variable)) return { from, options: [] };
    const symbol = index(probe, doc.spans).symbols.find((s) =>
      s.references.includes(key.from),
    );
    const entries = symbol?.edge ? schema.relationships : schema.labels;
    return { from, options: fields(entries, doc.bindings[variable]) };
  }
  const options = [];
  if (!doc.error) {
    for (const [label, types] of Object.entries(doc.bindings))
      options.push({ label, detail: types.join(" | "), type: "variable" });
    options.push(...functions);
  }
  const lead = prefix.match(
    /\b(?:CREATE|DROP|SHOW|ALTER|DETACH|OPTIONAL)\s+$/i,
  );
  if (lead) {
    const word = lead[0].trim().toUpperCase() + " ";
    return {
      from,
      options: keywords
        .filter((k) => k.label.startsWith(word))
        .map((k) => ({ ...k, label: k.label.slice(word.length) })),
    };
  }
  return { from, options: [...options, ...keywords] };
}
