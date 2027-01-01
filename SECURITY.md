# Security policy

CoordiNode Cypher parses untrusted queries. The Rust parser is recursive.
Before parsing, limit input size and nesting to fit the stack and memory
available to your application. The WebAssembly editor limits analysis to
32,768 UTF-16 code units, 32 open delimiters and 2,048 tokens. These editor
limits do not apply to direct Rust calls.

## Reporting a vulnerability

[Report a vulnerability privately on GitHub](https://github.com/structured-world/coordinode-cypher/security/advisories/new).
Keep reproducing inputs out of public issues. Include the affected version,
Rust or WebAssembly entry point, enabled features, input limits and a minimal
example with sensitive data removed. Describe what you expected and observed,
including any crash, hang or excessive resource use.

## Supported versions

Only the latest release receives security fixes.
