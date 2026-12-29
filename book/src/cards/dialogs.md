# Dialog Cards

`add_dialog_card` is the board's host contract for in-window dialogs —
the [smearor-dialog](https://smearor.github.io/smearor-dialog/)
pickers, say, floating on the table instead of blocking it. Unlike a
modal overlay dialog a dialog card is **non-modal**: it neither blocks
nor dims its siblings, and it moves, rotates and folds like every
other card.

<figure class="diagram">
  <img src="img/dialogs.svg" alt="A dialog card with a header strip and a picker body floating over application content and a sibling card; activated and cancelled signals both lead to close_card">
  <figcaption>the picker's own outcome signals close its host card</figcaption>
</figure>

```rust,ignore
let id = board.add_dialog_card(&picker, CardConfig {
    title: Some("Pick a color".into()),
    closable: true,
    ..Default::default()
});

// Stable id for a semantic dialog a consumer reopens — the
// `add_card_with_id` counterpart:
let id = board.add_dialog_card_with_id("settings", &picker, CardConfig::default())?;
```

## The contract

Two conventions are probed dynamically, so any widget can play — not
just the smearor-dialog pickers:

- a **`show-header` property**, when the widget has one, is switched
  off — the card's own title bar replaces the picker's;
- **`activated` / `cancelled` signals**, when the widget emits them,
  close the card via `close_card` — veto-capable through
  `card-close-request` and honoring `CardConfig::close_action`
  (`Remove` destroys the card, `Hide` parks it for reopening).

The card's own chrome doubles as the in-chrome cancel: the close
button does what the dialog's cancel signal would. `close_action`
decides whether closing destroys the dialog or hides it — `Hide`
suits pickers the user reopens repeatedly, paired with
`board.set_card_visible(&id, true)` to bring them back.

## Combine with ownership

`CardConfig::closes_with` chains a dialog card to its owner: closing
the owner cascades to the dialog, depth-first — a settings card can
never outlive the panel it belongs to. Cascaded closes are
administrative: they bypass the owned card's `close_action` and the
`card-close-request` veto.

Try it: `cargo run -p floating-board --example dialog_cards` — a pickers card opens
color, font and file pickers as separate board cards; picked values
play back into the demo (the chosen color tints the board backdrop).
