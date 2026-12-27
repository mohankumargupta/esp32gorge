# Plan 001 — ESPF parser (`RawESP32Project`)

## Goal

Turn a `<project>.espf.txt` file into an **untyped** AST named
`RawESP32Project`.

This is Stage 1 of the three-stage process:

1. **Parse** — text → `RawESP32Project`. Pure syntax; no descriptor or chip
   knowledge. First syntax error fails with a location. *(this plan)*
2. **Validate / resolve** — descriptors + chip table + section rules →
   typed, validated project model.
3. **Generate** — validated model → output directory (Cargo.toml, generated
   code, vendored runtime, `.esp32gorge/` metadata).

Stage 1 deliberately knows nothing about `<led>`, `<i2c>`, valid chip names,
required sections, or `$` references. It only enforces the grammar from
`001-preparation.md` / the old ESPF FILE FORMAT rules.

## Minimal example check

`examples/01.Basics/minimal/example.espf.txt` content is valid as written:

- `====` title block before the first section — valid.
- Sections in order: `esp32gorge`, `peripherals`, `devices`, `services` — valid.
- Header only has `<project>`, `<chip>`, `<runtime>` with string attributes — valid.
- Empty `peripherals` / `devices` / `services` — valid.
- `src/app.rs` matches the blocking two-function contract — valid.

**No content change needed; we can proceed.**

One repo-level thing to note (Phase 0 below):

- Example source files in `examples/` stay named `example.espf.txt`; the
  `<project>.espf.txt` convention applies only when an example is copied into
  a user's project folder (e.g. `minimal.espf.txt`). Parser and tests read
  `examples/01.Basics/minimal/example.espf.txt` as-is.
- `blink_async` currently has `<project name="blink" />`; should be
  `blink_async` (so when seeded into a user folder it becomes
  `blink_async.espf.txt`).

## Proposed AST (draft Blood shapes)

`core/espf.blood`, namespace `esp32gorge.core.espf`:

```blood
pub struct SourcePos {
    pub line: u64,      // 1-based
    pub column: u64,    // 1-based, counted in characters
}

pub struct RawAttribute {
    pub name: str,
    pub value: str,     // raw string content, no type conversion
    pub at: SourcePos,  // start of attribute name
}

pub struct RawElement {
    pub tag: str,               // e.g. "project", "led"
    pub attributes: Vec<RawAttribute>,
    pub at: SourcePos,          // position of '<'
}

pub struct RawSection {
    pub name: str,              // text after '#', e.g. "esp32gorge"
    pub title: Vec<str>,        // lines of the ==== comment block before it (empty if none)
    pub elements: Vec<RawElement>,
    pub at: SourcePos,          // position of '#'
}

pub struct RawESP32Project {
    pub sections: Vec<RawSection>,
}
```

Notes:

- `Vec` everywhere (not `Map`) keeps element, attribute, and section order
  deterministic and preserves duplicates for Stage 2 to diagnose.
- A `====` comment block attaches to the section that follows it; the block
  above `# esp32gorge` is therefore the project title.
- Attribute values stay `str`; "untyped" means no bool/int/pin parsing here.

## Parser API and error shape

```blood
pub fn parse(source: str) -> RawESP32Project fails { ParseError }
```

- Input is the file text already read by the caller; parser is pure and
  deterministic, no filesystem access.
- Fail closed on the **first** syntax error; no partial AST returned.
- Draft error:

```blood
pub enum ParseErrorKind {
    UnexpectedEnd,
    UnexpectedText,
    UnterminatedTitleBlock,
    EmptyTitleBlock,
    UnterminatedString,
    MalformedElement,
    MisplacedCommentBlock,
}

pub struct ParseError {
    pub kind: ParseErrorKind,
    pub at: SourcePos,
    pub detail: str,
}
```

- 1-based line and column; tabs count as one column; column counts characters
  (UTF-8 safe), not bytes.

## Grammar rules to implement (Stage 1 only)

Line endings: LF; strip an optional trailing `\r` per line (accept CRLF).

1. **Whitespace / blank lines**
   - Blank and whitespace-only lines are allowed between constructs.

2. **Title / comment block**
   - Opening line: optional surrounding spaces, then one or more `=` only.
   - One or more raw text lines (anything allowed, including blank lines).
   - Closing line: optional surrounding spaces, then one or more `=` only.
   - A block must be followed (after blank lines) by a `#` section header;
     otherwise `MisplacedCommentBlock`.
   - Blocks are allowed only between sections / at document start, never
     after elements within an open section (followed by element instead of
     `#` → error).
   - At most one title block before a section; consecutive blocks → error.

3. **Section header**
   - Trimmed line starts with `#`.
   - Optional spaces after `#`, then name matching
     `[A-Za-z_][A-Za-z0-9_]*`, then optional trailing spaces.
   - No trailing text or `//` comment on a section header.
   - Parser accepts any valid section name and any number/order of sections;
     requiring the four names in fixed order belongs to Stage 2.

4. **Element**
   - Optional leading spaces/tabs, then `<`.
   - Tag name matching `[A-Za-z_][A-Za-z0-9_-]*`.
   - Zero or more attributes: whitespace (spaces, tabs, or newlines — elements
     may span multiple lines), attribute name matching the same charset,
     optional spaces around `=`, then `"value"`.
   - Value is on one line, cannot contain `"`; single quotes are allowed.
     No backslash escape sequences in v1 (a `\` is an ordinary character).
   - Ends with optional whitespace, `/>`.
   - After `/>`: optional spaces/tabs, then optional `//` comment to end of
     line. Nothing else allowed on that line.
   - Self-closing only: `<tag>` without `/` or nested elements are grammar
     errors.
   - No `//` comments inside an open element or before `/>`; no title blocks
     inside elements.
   - Duplicate attribute names / duplicate tags are syntactically accepted
     (preserved in the AST) and diagnosed in Stage 2.

5. **Inline comments**
   - `//` is only valid after `/>` to end of line.
   - `//` inside a quoted attribute value is literal text.
   - Standalone `//` lines or `//` after a section header are errors.

6. **EOF**
   - EOF inside title block, quoted value, or open element → error at EOF
     location.

7. **Everything else**
   - Any unrecognized character/construct → `ParseError` at its position.

## Implementation steps

### Phase 0 — repo unblock (small)

- Populate `workspace.blood`:
  `Workspace { members: ["cli", "core", "tools/*"] }`.
- Give `core/package.blood` a real package (proposed `esp32gorge.core`) and
  make `core` compile; add `core/espf.blood` for Stage 1.
- Rename `cli` package/namespace from the default `hello` to `esp32gorge`
  (thin stub is enough for now) and add a dependency on the core package.
- Leave example files named `example.espf.txt` (copied to `<project>.espf.txt`
  only when seeded into a user folder); fix `blink_async` project name to
  `blink_async`.
- Confirm `just verify` (or `just check`) passes at repo root before parser
  work.

### Phase 1 — AST + parser skeleton

- Add `SourcePos`, `RawAttribute`, `RawElement`, `RawSection`,
  `RawESP32Project`, `ParseErrorKind`, `ParseError`.
- Add `parse(source: str) -> RawESP32Project fails { ParseError }` with a
  line-oriented scanner + small per-element cursor.
- No validation or descriptor knowledge.

### Phase 2 — minimal example path

- Implement title blocks, section headers, blank lines, EOF handling.
- Add tests that parse the exact minimal example text into the expected AST
  (one section titled `MINIMAL EXAMPLE` with comment lines, etc.).

### Phase 3 — elements, attributes, comments, full valid/invalid matrix

- Multi-line elements, inline `//` comments, quote rules, all error kinds
  and exact line/column positions.
- Test fixtures inline (raw strings) in `core/espf_tests.blood`.
- All four canonical examples were also checked against `parse`; keep a
  file-based integration test out of unit tests for now so tests do not
  depend on the process working directory.

## Test matrix (acceptance)

Valid:

- minimal example text (exact copy, including title block).
- helloworld / blink / blink_async examples.
- empty sections; blank lines everywhere legal.
- element spanning multiple lines.
- inline `//` comment after `/>`.
- single quote inside a double-quoted value.
- non-ASCII text in a title line and in an attribute value.

Invalid (assert kind + line + column):

- unterminated title block (EOF before closing `=`).
- title block not followed by `#` section header.
- `# esp32gorge extra` trailing text after section name.
- `<tag` EOF; `<tag>` not self-closing; nested `<a><b /></a>`.
- unquoted value, missing `=` , missing closing quote, value spanning lines.
- missing `/>`, stray text after `/>`, `//` standalone or before `/>`.
- section order violations are **not** parser errors (belong to Stage 2);
  parser returns AST containing sections in the order written.

## Done when

- `just verify` passes at repo root (workspace healthy, tests green).
- `parse` accepts minimal example and the other canonical examples without
  knowing any descriptor/section semantics.
- Every malformed case above fails via `ParseError` with correct location;
  no trap/panic on any input.
- Stage 2 validator can consume `RawESP32Project` without needing the raw
  source text (except original file path for messages).

## Assumptions to confirm (easy to change now)

1. No backslash escapes inside quoted attribute values in v1.
2. Tag/attr names: `[A-Za-z_][A-Za-z0-9_-]*`; section names:
   `[A-Za-z_][A-Za-z0-9_]*`.
3. `====` title blocks may also appear before non-first sections and attach
   to the following section; top block is the document title.
4. CRLF input is accepted by stripping one trailing `\r` per line.
