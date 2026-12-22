# Links and ranks

Part of the [data model](data-model.md): how pages refer to each other and how their order is kept.

## Links

All forms sit on one line; between the brackets there is no `[`, `]` or line break.

| Form | Meaning | Written by |
|---|---|---|
| `[[@<id>]]` | Page by id; survives renames | Editor (`[[` autocomplete) |
| `[[@<id>\|label]]` | Same, with custom text | Editor |
| `[[Title]]` | Page by title or alias, resolved when read | Typing by hand, imports |
| `[[Title\|label]]` | Same, with custom text | Typing by hand |

`<id>` is 26 lowercase Crockford base32 characters. A blank target or an invalid id makes the brackets plain text. Export rewrites id links to the exported file name.

## Rank rule

- A rank is a base-62 fraction written with `0-9A-Za-z` in ASCII order, so ranks compare as plain byte strings.
- A rank never ends with `0`: there is always room between two ranks, before the first and after the last.
- First child `V`; append bumps the first digit that can grow (`V` → `W`, `z` → `zV`); prepend lowers the first digit above `1` (`V` → `U`, `1` → `0V`); between two ranks takes the digit-wise midpoint (`V`, `W` → `VV`).
- Equal ranks (two devices inserting at once) sort by id.
