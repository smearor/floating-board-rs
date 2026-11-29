# Signals

The sim reports two edge-triggered events on `Card` — the hooks
consumers use for collision feedback and persistence:

| Signal | Fires on |
|--------|----------|
| `card-bumped` | a `ContactKind::Began` contact on the card's body — card↔card and card↔wall alike, at most once per card per tick |
| `card-settled` | `rested()` reports the card's body — exactly once when it comes to rest, not every still tick |

Both are parameterless (like the other `Card` signals): the consumer
queries whatever it needs (`contacts()` data is not part of the
signal). Emission happens after the sim borrows drop, so a handler may
safely re-enter board APIs — `layout_snapshot`, `set_position`, even
`add_card`.

```rust,ignore
card.connect_closure("card-bumped", false,
    gtk4::glib::closure_local!(|card: floating_board::Card| {
        card.add_css_class("floating-card-bumped");
        gtk4::glib::timeout_add_local_once(
            std::time::Duration::from_millis(150),
            move || card.remove_css_class("floating-card-bumped"),
        );
    }),
);

card.connect_closure("card-settled", false,
    gtk4::glib::closure_local!(move |card: floating_board::Card| {
        save(board.layout_snapshot());   // auto-persist on rest
    }),
);
```

## The bump flash convention

The shipped stylesheet carries a dormant rule:

```css
.floating-card { transition: filter 180ms ease-out; }
.floating-card-bumped { filter: brightness(1.4); }
```

Applying the class (as above) glows the card briefly — `filter` acts
on the rendered silhouette, so it works on every shape including the
`push_fill`-clipped polygons and the annulus ring. The lib never sets
the class itself; bump presentation stays a consumer choice.

## Typical uses

- **Bump**: flash, sound, satellite nudge, game logic ("A hit B").
- **Settled**: layout persistence (snapshot positions once everything
  lies), tear-off reset, magnet-zone reactivation — anywhere "wait
  until the motion is done" was previously guesswork.
