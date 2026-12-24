# Design: the datetime extension (`duration`, `relative-time`)

Status: being built, 2026-12-24. Done: ABI 12, `ordered_bounds`, and the
ext core (parser, formatter, config check, index spec) with host tests over
the C ABI. To do: the bindings, parity tests, packaging and first publish
([Work](#work)).

Source: `rm-bench-data/HANDOFF-alizarin-datetime.md` (RM side). This note
checks that handoff against alizarin and Ros Madair (RM), and sets out the
integer-ticks model proposed in review. It replaces the handoff's
"Proposed datatypes" and "The main technical obstacle" sections, and
answers its open questions; where the handoff says ABI 11, read 12. Its
work list stands, with the additions under [Work](#work).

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

- `unit`: `second`, `hour`, `day`, `month` or `year`. One tick is
  `10^-precision` of the unit; `precision` is −15 to 15 and defaults to 0. A
  negative precision makes a tick a multiple of the unit: `year`/−3 counts
  millennia, `year`/−6 millions of years. Calendar units (`month`, `year`)
  take no precision above 0, because Temporal (see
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

jiff caps what a node reads at ±19,998 years of input after the shift
(`P19999Y`, `P7304485D` and `P239977M` are refused), whatever the tick
count allows. So without a negative precision a value is at most about
20,000 years; at `year`/−3 about 20 million, at `year`/−6 about 20 billion.
Geological and astronomical spans need a negative precision.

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
- **Precision below 0: the shift the other way** (decided 2026-12-23). The
  decimal point moves `−precision` places left, so on `year`/−3
  `P1234000Y` reads as `P1234Y`, 1234 ticks. Moving it left makes
  fractions, and jiff refuses those on years, months, weeks and days, so
  `P1234567Y` becomes `P1234.567Y` and is refused. That value falls between
  the node's ticks anyway. jiff's refusal is passed on with both strings:
  the original, and the one read on the node's scale. A mixed input jiff
  accepts after the shift (`P1000DT12H` on `day`/−3 is `P1DT0.012H`) is
  caught by the between-ticks check. No shift between precision 0 and 9:
  jiff reads the input as written.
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
value shape, config and code, but not their meaning:

- **A duration is a length** (*how long*). Two durations add up to a duration.
- **A relative time is a position** (*when*). A position minus a position is
  a duration, and a position plus a duration is a position. Two positions
  cannot be added.

This is the split between points and displacements. jiff draws it with
`civil::Date` and `Span` (`Date − Date` is a `Span`; there is no
`Date + Date`), and Temporal with `PlainDate` and `Duration`. The datatype
name is the only place a node says which it holds, so there are two names.

### A value is a span one tick wide

A `relative-time` value denotes the span **[ticks, ticks + 1)** at the node's
resolution, not an instant. On a `day` node, `P7D` is that whole day, not
midnight at its start. This matches CIDOC's P82 *at some time within*: a
span the event falls inside. The index key stays `lo = hi = ticks`. Every
value on a node is one tick wide, so ordering by the start loses nothing,
and "on day 8" is the one tick with no special query rule (Q7).

### Elapsed, not ordinal

Values count **elapsed** units: `P0D` is the epoch's own day, and `P7D` is
the eighth day. Labels count **ordinally**, from 1, so `P7D` is "day 8". This is
jiff's convention (checked against 1.1.1): 8 March − 1 March is `P7D`, and
`day_of_year` of 1 January is 1. Storage, ISO input and output, and queries
are all elapsed. An ordinal label ("day 8") belongs to a later display
renderer and never reaches stored values.

### CIDOC (Q3)

- **`duration`:** an E54 Dimension. P191 *had duration* takes one, from an
  E52 Time-Span.
- **`relative-time`:** an E52 Time-Span. Its P82 *at some time within* is
  an E61 Time Primitive in the node's reference system: its epoch, unit and
  precision, counting elapsed units. The precedents for a numeric position
  from an origin are W3C OWL-Time's `time:TimePosition` in a `time:TRS`,
  and radiocarbon BP (origin 1950). A value may also link to the epoch's
  event with a qualitative relation (P176 *starts before the start of*), so a
  reader who knows nothing of the reference system still gets the order.
  The property numbers are from CRM 7.1.x and need checking against the
  current release before a graph declares them.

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
  that already exists, with no ABI of its own. RM's emitter and compiler both
  call it, as they call `date_bounds` today. This is neither of the handoff's
  options 1 and 2.
- **Bounds.** For these datatypes `lower(X) = upper(X) = ticks`. A value is
  one tick wide ([above](#a-value-is-a-span-one-tick-wide)), so "from `P7D` to
  `P7D`" on a `day` node is that whole day. Matching ticks is enough.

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

   *Verified:* core had no such hook, and `node_config_fn` errors were
   swallowed. ABI 12 adds `check_node_config` (decided 2026-12-22): graph
   mutations ask the handler before adding a node, changing its config or
   changing its datatype, and fail with its reason. The same ABI gives
   display render the node's config, which it needs to write ticks as ISO,
   and passes coerce's and render's arguments by pointer.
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
- **Q3, CIDOC reading of `relative-time`:** an E52 whose P82 is an E61 in
  the node's reference system ([above](#cidoc-q3), decided 2026-12-22).
- **Q4, where epochs are named:** in node config (`epochDefault`), with an
  optional per-tile override. A resource to link to can come later, if
  two models need to share an epoch.
- **Q5, ordering route:** the core `ordered_bounds` above.
- **Q6, `edtf`:** left alone.
- **Q7, point bounds:** settled by the one-tick span. Values count elapsed
  units, and "day 8" is a label only (decided 2026-12-22).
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
   stub. The JS package registers `coerceJson` and `renderDisplayJson` beside
   `coerce` and `renderDisplay`, as linked-text's does, so values reach its
   WASM as JSON text. Until these bindings exist, CI's extension-matrix guard
   fails ("datetime has no wasm/python/napi binding"); that is expected.
3. **First publish on every registry, then a Trusted Publisher for each**
   (owner `flaxandteal`, repository `alizarin`), as linked-text did at
   alpha.160 (decided 2026-12-24). Nothing can be published before step 2.

   | Registry | Package | Workflow | Environment |
   |---|---|---|---|
   | crates.io | `alizarin-datetime-core` | `release.yml` | none |
   | npm | `@alizarin/datetime` | `release.yml` | blank |
   | npm | `@alizarin/datetime-napi` | `release-napi.yml` | blank |
   | PyPI | `alizarin-datetime` | `release-python.yml` | `pypi` |

   Two things fix the order. The core crate is built against ABI 12, which
   reaches crates.io (`alizarin-extension-api` alpha.161) only in the tag's
   own run, so it can't be published by hand before the tag. The napi
   package bundles four platforms, so only CI builds it, and
   `release-napi.yml` has no build-only mode. So:

   1. Before the tag, at the release commit: dispatch `release-python.yml`
      with `publish_pypi: false`, `twine upload` the `alizarin-datetime`
      wheels and sdist from its artifacts by hand, and add the PyPI
      publisher. A pending publisher doesn't work for an extension: the
      shared OIDC token is scoped to the projects that already exist.
   2. Tag. Everything already on a registry publishes; the crate and both
      npm packages fail (crates.io: "Trusted Publishing tokens do not
      support creating new crates"; npm: a misleading 404).
   3. From the tag, by hand: `cargo publish` in `ext/datetime/core`, and
      `npm publish <tarball> --tag alpha --access public` for each npm
      package, with the tarballs CI built. npm needs a terminal, for the
      passkey.
   4. Add those three Trusted Publishers, then re-run the failed legs: each
      finds its version already there, which the workflows accept.

   The tag's run is red until then, and these first versions carry no
   provenance, as linked-text's don't. From the next release on, all four
   publish through OIDC.
4. RM: `KeySpace::Ticks`; the emitter and compiler call `ordered_bounds`; a
   coverage count for values on another epoch. RM is on alpha.158 and needs
   the release that carries (1). cairn-world is on alpha.148.
