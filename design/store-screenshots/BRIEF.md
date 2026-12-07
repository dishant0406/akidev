# Store screenshots: brief

Built from a web search on 7 Dec 2026. Google Images, then guides from ScreenFast, AppScreenMagic, ShotLingo and Google Play size pages. The images were seen in the browser. The numbers (such as "20 to 35 percent more installs") come from tool vendors, so treat them as direction only.

## What the best sets in every category do

- One idea per picture, and one headline of about five words. The headline says what you get, not what the feature is called.
- One look for the whole set: same type, same colours, same phone position rules. A set with a different colour per picture looks rushed.
- The real app screen is the proof. The art around it only sets the mood.
- The first two or three pictures carry the page. Most people never scroll further.
- Populated screens. Empty or sparse screens read as a dead app.
- Social apps show a lively feed. Finance and tools show clean, trusted data. Wellness apps are calm and soft. Entertainment shows the content. Pro tools may show dense UI.
- A last picture closes with trust: privacy, rating, or a promise.
- 2026 trend: 3D tilted phones with depth, glass cards that float over the phone, soft glow, and big type. A flat, frameless phone is the quiet alternative.
- Thumbnails matter. Test every picture at the size of a thumb.

## What rivals look like (manga and comic readers)

Dark backgrounds, neon blue or purple, crowded cover walls, small text. Almost none look calm or bright. Akidev is bright, yellow and soft, so it stands out in a row of search results.

## Our rules

- One yellow, `#FFD21F`. White and warm cream. Black text. No second accent.
- Type: Katagami Sans for headlines, Allo for small text (the two fonts the site already ships).
- Phone: the iPhone 17 frame from `apps/web/public/phone`, tilted in 3D with a visible edge, a soft floor shadow and a few glass chips that float in front of it.
- Chips show only things the app really does.
- Pictures are the app's made-up art. No real series, no rival names, no ratings, no "#1".
- Seven pictures per store, in this order: all-in-one, series, reading modes, library, books, read aloud, privacy.

## Sizes

- App Store: 1320 x 2868 (6.9 inch iPhone). Apple scales it down for the smaller sizes.
- Google Play: 1080 x 1920 (9:16, at least 1080 wide, PNG without transparency).

## How to rebuild

```bash
cd design/store-screenshots
node build.mjs
```

Output goes to `out/ios` and `out/play`.
