# Undergrowth website

A single static page: `index.html`, `style.css` and the screenshots in `img/`.
No build step, no JavaScript, no external fonts, CDNs, trackers or cookies.

## Preview

From the repository root:

```sh
python3 -m http.server -d website
# open http://localhost:8000/
```

## Placeholders to fill in

The call-to-action buttons in the "want in?" box (section `#join`, id `follow`) point back at
`#follow` until real links exist. Each one is marked with a `data-placeholder` attribute and an
HTML comment above it. Search for `PLACEHOLDER` in `index.html`:

| Placeholder | Button | What to put there |
|---|---|---|
| `FOLLOW_URL` | Get notified | Announcement channel / newsletter / chat room where new ages are announced |
| `TESTFLIGHT_URL` | Ask for a test-flight seat | How to ask for a seat at the next test flight (form, chat, email) |
| ~~`SOURCE_URL`~~ | Source code | done: https://github.com/vpavlin/undergrowth |

Also worth checking before publishing:

- **Licence:** the footer says "Code: MIT licence" (matches `Cargo.toml`); add a `LICENSE` file
  to the code repository when it goes public.
- **Status list** (section `#join`): update it as Storage and on-chain seals land, and when
  day length changes from the 10-minute test-flight days.
- **"Undergrowth" is a working title** (see `docs/DESIGN.md` §16); the page says so in the
  status list and footer.
- There is one external link: `https://logos.co`.

## Images

All screenshots are full-window captures of the Basecamp app (1600×1000) from
`shots-candidates/` (not committed; see `.gitignore`), cropped to the game area (Basecamp
sidebar and tab bar removed: `-crop 1500x958+92+34`) and saved as WebP (quality 85, ~35–120 KB each):

| File | Source | Used for |
|---|---|---|
| `img/start.webp` | `start-screen.png` (top 528 px only; cuts off the test-flight server address) | Hero |
| `img/overview.webp` | `overview-spore-mention.png` | "The game in one minute" |
| `img/issues.webp` | `old-61-issues.png` (earlier build) | Build |
| `img/talk.webp` | `talk-private.png` | Cooperate |
| `img/diplomacy.webp` | `diplomacy-keepers.png` | Conspire |
| `img/age-over.webp` | `old-12-age-over.png` (earlier build) | Betray / how an age can end |
| `img/chronicle.webp` | `chronicle.png` | Nobody runs the game (state roots) |

Recreate one with ImageMagick, e.g.:

```sh
convert shots-candidates/chronicle.png -crop 1500x958+92+34 +repage -strip \
  -quality 85 -define webp:method=6 img/chronicle.webp
```

The fingerprints visible in screenshots (e.g. `6C49-4C25-4091`) are public test identities.

## Sources for the copy

`docs/DESIGN.md`, `docs/adr/` (esp. 0011 originality, 0016 open archive, 0018 no central
points, 0023 one world per age, 0025 keepers, 0026 Delivery), `playtests/*/SUMMARY.md` (the
stories are from playtest E, plus the poaching story from playtest A) and
`modules/undergrowth_core/rust-lib/engine/content/issues.json` (80 issues in 16 chains).
