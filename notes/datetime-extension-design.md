# Design: the datetime extension (`duration`, `relative-time`)

Status: draft for markup, 2026-12-22. Nothing is built yet.

Source: `rm-bench-data/HANDOFF-alizarin-datetime.md` (RM side). This note
checks that handoff against alizarin and Ros Madair (RM), and sets out the
integer-ticks model proposed in review. It replaces the handoff's
"Proposed datatypes" and "The main technical obstacle" sections. Its work
list stands, with the additions under [Work](#work).

## Checked against the code

- **Core passes an extension's index spec through unchanged.**
  `datatype_index_spec` asks the registry first, before its built-in
  fallback (`crates/alizarin-core/src/datatype_index.rs:112`).
- **A handler with no Derive registers on every binding.** filelist
  registers only `coerce` and `renderDisplay` (`ext/filelist/js/src/main.ts:178`).
- **`coerce_edtf` accepts any non-empty string**
  (`type_coercion/scalars.rs:66`). The extension leaves `edtf` alone (Q6).
- **RM chooses a quantiser by datatype name in three places**, so "RM treats
  an unknown `Ordered` datatype as an integer" is more than one change:
  - the emitter's ordered melt (`ros-madair-emit/src/parquet.rs:1120`)
    drops any other datatype (`_ => None`), so it gets no index row;
  - the query compiler's `key_space` / `quantize_ordered_bounds`
    (`ros-madair-compile/src/facet.rs:640`) rejects the bound as
    "not a valid value";
  - `KeySpace` equality decides whether two fields share facet boundaries.

## The value model: integer ticks

Each node fixes a **scale**. Each value is a whole number of ticks on that
scale. The index key is the tick count, so zone maps are plain integer zone
maps, and nothing needs reading again at query time.

### Node config

```json
{
  "unit": "second",
  "precision": 6,
  "epochRequired": false,
  "epochDefault": "voyage"
}
```

- `unit`: `second`, `hour`, `day`, `month` or `year`. On the fixed units
  (`second`, `hour`, `day`) one tick is `10^-precision` of the unit;
  `precision` is 0 to 15 and defaults to 0. Calendar units (`month`, `year`)
  count whole units only and take no `precision`, because Temporal (see
  [Parsing](#parsing-jiff)) gives years and months no fractions. There is no separate
  microsecond or femtosecond unit: microseconds are `second`/6 and
  femtoseconds `second`/15. `hour` and `day` are there because 3600 and
  86400 are not powers of ten. `day` is the natural resolution for history
  and for `relative-time` counts ("day 8").
- **Calendar units: `month` and `year`.** These form a separate family from
  the fixed units (second, hour, day), and values never convert between the
  families (decided 2026-12-22). A `year` is 12 `month`s exactly. A year is
  never given a length in days.
- `epochRequired`, `epochDefault`: see [Epochs](#epochs). Only on
  `relative-time`.

### Tile value

```json
{ "ticks": 825000000, "epoch": "voyage" }
```

- `ticks`: a JSON integer within ±(2^53 − 1), so that WASM's `f64` holds it
  exactly. Outside that range coercion is refused on every binding, so all
  three bindings agree.
- `epoch`: optional, and only on `relative-time`.

The tile value is the only form that is not ISO.

### ISO 8601 in and out (for now, the only form)

- **Input** (coerce, CSV cells, query bounds): an ISO 8601 duration
  (`P7D`, `PT9H`, `P1DT12H`, `PT0.000000000000001S`). A leading `-` (ISO
  8601-2) gives a negative value, which a `relative-time` before its
  epoch needs. Only hours, minutes and seconds can have a fraction, and only
  the smallest component present (Temporal's rule), so `P0.5Y` is refused:
  write `P6M`. `relative-time` takes the same string: the duration from its
  epoch. Parsing is jiff's ([below](#parsing-jiff)).
- **Two unit families, no conversion between them.**
  - Fixed (`second`, `hour`, `day` nodes): minute 60 s, hour 3600 s,
    day 24 h, week 7 days.
  - Calendar (`month`, `year` nodes): year = 12 months.

  A value converts only within its node's family. `P1Y` on a `day` node is
  refused, `P1D` on a `year` node is refused, and a mixed `P1Y2D` is
  refused on every node.
- **Why.** ISO 8601 gives a year no length without an anchored start:
  `P2Y` is 730 or 731 days depending on where it starts. XML Schema's
  `xs:duration` keeps months and seconds apart for this reason, and its
  durations are only partly ordered (`P1M` against `P30D` has no answer).
  Keeping the split but making it per node, not per value, keeps a total
  order within each node. The extension never invents a length for a year.
  The one remaining departure from ISO is the fixed 24-hour day, which ISO
  treats as nominal too, because of DST.
- **Examples.** `P1Y6M` is 18 ticks on a `month` node and is refused on a
  `year` node, which counts whole years only. `P2Y` is 2 on a `year` node
  and 24 on a `month` node.
- **The cost.** A node cannot hold both "2 years" and "45 days". Mixed
  sources, such as ages written `P2Y3D`, have to pick a family or use two
  nodes. The refusal names the family the node uses.
- **Input that falls between ticks is refused, not rounded.** The error
  names the precision it needs. For example, `PT1S` on an `hour`/0 node.
- **Output** (display, export, query echo): one canonical ISO string built
  from ticks, in the node's family. Fixed nodes use `D`, `H`, `M` and `S`,
  with a fraction on `S` only, so `PT36H` is written `P1DT12H`. Calendar
  nodes use `Y` and `M`, so `P18M` is written `P1Y6M`. The form a value was
  entered in is not kept.

### Ranges

| scale                     | tick      | ±2^53 ticks is about  |
|---------------------------|-----------|-----------------------|
| `second`/15 (femto)       | 1 fs      | 9.0 seconds           |
| `second`/9 (nano)         | 1 ns      | 104 days              |
| `second`/6 (micro)        | 1 µs      | 285 years             |
| `second`/3 (milli)        | 1 ms      | 285,000 years         |
| `second`/0                | 1 s       | 285 million years     |
| `hour`/3                  | 3.6 s     | 1 billion years       |
| `hour`/0                  | 1 h       | 1 trillion years      |
| `day`/2                   | 14.4 min  | 247 billion years     |
| `day`/0                   | 1 day     | 24.7 trillion years   |
| `month`                   | 1 month   | 750 trillion years    |
| `year`                    | 1 year    | 9 quadrillion years   |

Precision engineering and optics use `second`/15 for pulse widths and
similar. Spans over 9 seconds at that resolution do not fit, and that limit
comes from WASM's numbers. Lifting it would mean storing ticks as strings in
the tile.

### Parsing: jiff

The ext core uses [jiff](https://docs.rs/jiff) (1.x, `default-features =
false, features = ["std"]`, whose only dependency is `jiff-core`). It
follows TC39 Temporal, the specified model behind JavaScript's `Temporal`,
so the conventions are written down elsewhere and not invented here. These
were checked against jiff 1.1.1 on 2026-12-22:

| case | jiff |
|---|---|
| `P1Y` against `P365D`, no start | error: years need a relative reference time |
| the same comparison from 2024-03-01 | equal. From 2023-03-01: `P1Y` is longer |
| `P2D` against `PT48H` | equal only with the explicit "days are 24 hours" option |
| 2024-01-31 + `P1M` | 2024-02-29 (clamped to the month's end) |
| 2024-01-31 + `P1M1D` | 2024-03-01 (months first, then days) |
| 2024-02-29 + `P1Y` | 2025-02-28 |
| `P0.5Y` | refused: no fraction on years or months |
| `PT0.000000001S`, `PT0,000001S` | parsed (comma or point) |
| `PT0.000000000000001S` | refused: nanoseconds are the finest |

How the extension uses it:

- **Fixed nodes** parse with jiff, then sum ticks from the span's integer
  fields (days at 24 h, hours, minutes, seconds, milli-, micro- and
  nanoseconds) in `i128`. **Never use `Span::total`**: it returns an
  `f64`, which is only good to 512 ns at 3.6×10^18 ns, and the loss would be
  silent.
- **Precision above 9: the shift.** Scaling a fixed-unit duration by 10^k
  is exact, because every fixed unit is linear. So for `k = precision − 9`
  the decimal point of **every** number in the string moves `k` places
  right before jiff parses it (`PT1M0.5S` has two numbers). jiff's
  nanoseconds are then ticks. On `second`/15, `k = 6`: 1 fs,
  `PT0.000000000000001S`, becomes `PT0.000000001S`, which is 1 ns, which is 1 tick.
  The 2^53-tick cap (about 9 s) is about 9×10^6 s after the shift, well within
  what jiff holds (`P3000000D` parses). A parse error quotes the original
  string, with jiff's reason.
- **Calendar nodes** parse with jiff and take only the years and months.
  Any other component is refused.
- **Output** comes from a small formatter of ours, from ticks to canonical
  ISO. Formatting is the easy direction. A round-trip test checks that every
  output parses back to the same ticks.

### Dated epochs (later)

An epoch with a calendar date (`"epochs": {"voyage": "1850-03-01"}`) makes
calendar arithmetic determined: `1850-03-01/P1Y2D` is ISO's own interval form.
For `relative-time` on such an epoch:

- the two families may mix, since jiff resolves `P1Y2D` from the date
  (clamping month ends, adding months before days, using the proleptic
  Gregorian calendar);
- ticks are stored in a fixed unit (days or finer), resolved against the
  date, so `P1Y` and `P365D` sort correctly against each other;
- values on different dated epochs can be turned into absolute days, which
  relaxes the effective-epoch indexing rule;
- output is rebuilt from ticks and date (whole years, then months, then
  days), so a hand-entered `P365D` would come back as `P1Y`;
- changing an epoch's date goes through `datetime.rescale`.

Undated, named epochs come first, as the handoff's use case needs. Dated
epochs add a config key without changing the tile shape.

## Epochs

`relative-time` is a `duration` with an epoch. The two datatypes share the
value shape, config and code. They stay two datatype names because the node's
CIDOC class differs (E54 Dimension for `duration`; Q3 for `relative-time`),
and the datatype is how an export knows which.

| config | tile `epoch` | meaning |
|---|---|---|
| no default, not required | absent | a pure offset, with no epoch |
| `epochDefault: X` | absent | counted from X |
| `epochDefault: X` | `Y` | counted from Y |
| `epochRequired: true`, no default | absent | refused |

**Indexing rule:** only values on the node's **effective epoch** are indexed.
That is the default, or no epoch when there is no default. A value on another
epoch is kept and displayed, but gets no ordered row, and RM counts it the
same way it counts unreadable dates. Without this rule, one zone map would mix
counts from different starts, and a range query would return wrong rows
silently.

## Ordering: index contract

- The handler returns `IndexClass::Ordered` with **one key**: `ticks` as a
  base-10 `i64` string. The ordered row has `lo = hi = ticks`.
- `IndexClass::Ordered`'s doc says keys are RAW. It gains this exception:
  an extension's Ordered keys are already integers on the node's scale.
- RM's `KeySpace` gains `Ticks { datatype, unit, precision, epoch }`. Two
  fields share facet boundaries only when all four match.
- **One reading for both sides.** Core gets
  `quantize::ordered_bounds(registry, datatype, raw, config) -> Option<(i64, i64)>`.
  It runs the handler's `coerce` and then its `index_spec` over the registry
  that already exists, so the ABI stays at 11. RM's emitter and compiler both
  call it, as they call `date_bounds` today. This is neither of the handoff's
  options 1 and 2.
- **A point, not a span.** For these datatypes `lower(X) = upper(X) = ticks`.
  So "from day 8 to day 8" matches only 8.00, whereas `0812` on a date field
  covers the whole year. "During day 8" is a range from day 8 to just before
  day 9. Q7 asks whether that is what RM's query layer should present.

## Downsides of the ticks model

1. **The scale cannot change after data exists.** Every tick is read
   through `unit` and `precision`, and every value that omits an epoch is read
   through `epochDefault`. Changing any of them reinterprets those values
   silently. **Proposed:**
   - an ordinary node-config edit that changes these three is refused;
   - they change only through an extension mutation, `datetime.rescale`
     (registered the way clm's `reference_change_collection` is). It
     rewrites the config and every tile's ticks in one change, and refuses
     the change if any value would fall between ticks or out of range.

   *To verify:* whether core lets an extension refuse a node-config edit to
   its own datatype. If it does not, that hook is part of the work.
2. **The scale is chosen per node, up front.** Choose it too coarse and
   inputs are refused; too fine and the range shrinks (the table above).
   `datetime.rescale` is the way out.
3. **Years and days never meet.** A query cannot compare a `year` node
   with a `day` node. That is by design, but it surprises anyone who
   thinks of 18 months as about 548 days.
4. **The value as entered is not kept.** `P1DT12H` and `PT36H` store the same
   ticks, and both are written back as `P1DT12H`.
5. **An epoch held in another field is outside the extension's checks.**
   `coerce` sees one node's value, so it cannot enforce `epochRequired` from
   a sibling node, and the index cannot tell which epoch a value is on.
   Values like that need `epochRequired: false` and no default, and a
   query has to filter on the sibling field as well. If this case matters,
   it needs a tile-level validator, which core does not have.
6. **Days are counted days.** A day is 24 h by definition, with no leap
   seconds. Nodes on different scales never share facet boundaries.

## Open questions (handoff numbering, plus Q7)

- **Q1, one extension:** yes (recommended). One crate set, `ext/datetime/`.
- **Q2, calendar units:** accepted only on `month` and `year` nodes, and
  never converted to or from days (above).
- **Q3, CIDOC reading of `relative-time`:** open.
- **Q4, where epochs are named:** in node config (`epochDefault`), with an
  optional per-tile override. A resource to link to can come later, if
  two models need to share an epoch.
- **Q5, ordering route:** the core `ordered_bounds` above.
- **Q6, `edtf`:** left alone.
- **Q7, point bounds:** should RM's query layer present "on day 8" as the
  range from day 8 to before day 9, or leave that to the caller?
- **Femtoseconds:** kept, as `second`/15, for precision engineering and
  optics (decided 2026-12-22).
- **Formats:** ISO 8601 is the only form read and written for now, apart
  from the tile value (decided 2026-12-22). A friendlier display, such as
  "day 8, dawn", can come later as a renderer over the same ticks.

## Work

The handoff's list applies, plus:

1. Core: `quantize::ordered_bounds`, the `IndexClass::Ordered` doc
   exception, and tests over a fake registered handler.
2. `ext/datetime/` (core, wasm, napi, python, js), copied from
   `ext/linked-text/`. Coerce, display and index spec in its core, over
   jiff (with the shift and the integer sums); the formatter and its
   round-trip test; a check that jiff builds for `wasm32-unknown-unknown`
   without its `js` feature; parity tests on every binding; a typed Python
   stub.
3. **First publish on every registry before tagging:** npm (JS and napi),
   crates.io (the ext core crate) and PyPI. Then a Trusted Publisher for
   each. See the release memory.
4. RM: `KeySpace::Ticks`; the emitter and compiler call `ordered_bounds`; a
   coverage count for values on another epoch. RM is on alpha.158 and needs
   the release that carries (1). cairn-world is on alpha.148.
