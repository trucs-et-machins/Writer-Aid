# ADR 0046: Almost the same name

- **Status:** accepted (2027-01-02), for backlog item WB-83
- **Context:** "Thessalie" typed for "Thessaly" is a slip. "Marin" next to "Maren" may be another
  person. A list of slips that is often wrong is soon not read at all.
- **Decision:** the names screen (`/wiki/names`) starts with the words of the manuscript that are
  close to a name of the wiki. Each is a question: Fix, Leave or Another name. It is worked out
  in memory when the screen opens. Nothing new is stored, and nothing changes by itself.

## How close

`wa_domain::close` compares letters without accents, capitals, apostrophes, hyphens and spaces.

| | Example | Listed when |
|---|---|---|
| Same | `Eloise`, `Éloïse`; `Port Ervel`, `Port-Ervel` | the name has 5 letters or more |
| Same sound: double letters, `ph`/`f`, `c`/`k`, `s`/`z`, `-y`/`-ie`; or two letters swapped | `Thessalie`, `Thessaly` | as above, and the same first letter |
| One letter | `Gullmare`, `Gullmere` | 7 letters or more, the same first letter, the same ending, and **rare** |

*Rare*: at most three times, the name at least four times as often, and never both in one
sentence. The ending counts because it is how people are told apart (`Louis`, `Louise`; `Erik`,
`Erika`; `the Vanes`). From 8 letters a last letter may be missing.

A family name is also listed when it is short, if the right first name stands before it:
`Ambrose Tul` for `Ambrose Tull`. Not the other way round: `Louise Tull` may be a sister.

## Never listed

- A word of any page's name, or of the writer's dictionary.
- A word that another name stands beside: `Thessalie Vale` is not Thessaly Brandt.
- An ordinary word: one the book also writes without a capital, or one a bundled dictionary knows
  without a capital. Both languages are asked, whatever the spelling setting.
- A name a dictionary knows (`Lukas`, `Sophie`), unless it sounds like the wiki's and is rare.
  *Thessalie* is in the French dictionary, so such words cannot all be left out.

## Who does what

- **Real words are checked by the editor's spelling code** (`WaEditor.knownWords`), because the
  dictionaries are files of the interface. The backend answers with candidates, and the screen
  drops the real words. If the dictionaries cannot be read, the screen says so and lists nothing.
- **Fix is a replacement** ([ADR 0039](0039-replace-across-the-book.md)) of one place, or of all:
  a snapshot of each page first, one Undo, and a page that changed meanwhile is left alone.
- **Leave** lasts until the vault locks, like Ignore in the same screen: a list of words from the
  book is writing, and keeping it would be a stored change to ask the writer about.
- **Another name** makes a page. The word is then a name, and is never asked about again.

## When a page gets its name

The warning there is looser: `Maren` and `Marin` are worth a line before the second is used for
300 pages. It is a quiet line under the title or in the message after `[[Name]]`, it names the
other page, and it never stops anything. It does not come back on the next visit.

- **Known limits:** short names (`Iris`, `Maren`) are only watched when a page is named. Slips that
  are real words (`Brand` for `Brandt`) are not listed. Names inside links, headings and words in
  capitals are not read.
- **Alternatives:** a distance of two letters (in our lists, mostly other people); a spelling
  library in Rust (a new dependency, and the dictionaries twice in the app); a finding in
  Continuity (its cards cannot change text, and making a page is already in the names screen).
