---
npm/@spotlab/range: patch
---

`comboOf` and `parseRange` now reject a hand that names one card twice (`AsAs`) with a `SpotlabInputError`, instead of accepting it. The message for an invalid `comboOf` token now names the bad character (for example `Invalid rank: Z`).
