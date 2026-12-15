# Publishing ScreenVeil on the Microsoft Store

Your PC runs **Smart App Control**, and it blocks any app that isn't signed and known to Microsoft. That is why ScreenVeil builds from GitHub won't open on your laptop. Apps installed from the Microsoft Store are signed by Microsoft, so Smart App Control lets them run. They also update automatically, and anyone can install ScreenVeil with one click. The Store only receives the finished package.

Each step below says who does it: **You** (needs your identity or account) or **Claude** (repo changes).

---

## 1. Create your Partner Center account (You, about 15 minutes, then a wait)

1. Go to <https://storedeveloper.microsoft.com> and choose **Individual developer**.
2. Sign in with your personal Microsoft account (the one you use for Windows is fine).
3. Fill in your name and address, then verify your identity with the photo-ID step Microsoft shows you.
   - Registration for individual developers is free at the time of writing. If the page asks for a fee, that's Microsoft's current price.
   - Verification can take from a few minutes to a few days. Partner Center emails you when it's done.

## 2. Reserve the name "ScreenVeil" (You, 2 minutes)

1. Open **Partner Center → Apps and games → New product → MSIX or PWA app**.
2. Type **ScreenVeil** and click **Check availability**, then **Reserve product name**.
   - If it's taken, try *ScreenVeil Privacy Curtain* and tell Claude which name you got.

## 3. Send Claude the package identity (You, 1 minute)

1. In your new app, open **Product management → Product identity**.
2. Copy these three lines and paste them to Claude in the chat. They are public identifiers, not passwords.
   - `Package/Identity/Name` (looks like `12345YourName.ScreenVeil`)
   - `Package/Identity/Publisher` (looks like `CN=1A2B3C4D-…`)
   - `Package/Properties/PublisherDisplayName` (your publisher name)

## 4. Build the real Store package (Claude)

Claude puts those values in [`packaging/msix/store-identity.json`](../packaging/msix/store-identity.json), pushes, and CI builds `ScreenVeil-<version>-store.msix` with your identity. It's attached to the GitHub Actions run as the **ScreenVeil-…-store** artifact. Claude gives you a direct link and the file.

## 5. Fill in the submission (You, about 30 minutes, with the text below)

In Partner Center click **Start your submission**. Fill each section:

| Section | What to choose |
|---|---|
| **Pricing and availability** | Free, all markets, Public audience |
| **Properties** | Category **Productivity** (or Utilities & tools). Privacy policy: see [the privacy policy section](#privacy-policy). Leave the other boxes unticked. |
| **Age ratings** | Answer the questionnaire: no violence, no user-to-user chat, no purchases, no personal data shared. ScreenVeil will get the lowest rating (3+ / Everyone). |
| **Packages** | Drag in the `.msix` file from step 4. |
| **Store listings → English** | Paste the text from [the listing text section](#listing-text-copy--paste); add the screenshots and art below. |
| **Submission options** | Paste the *runFullTrust* note from [the certification notes section](#notes-for-certification). |

Click **Submit to the Store**. Certification usually takes **1–3 business days**. Microsoft emails you the result. If they ask for changes, forward the message to Claude.

### Images to upload

- **Screenshots** (at least 1, 1366×768 or larger): the PNGs from the latest CI run's **store-screenshots** artifact, or your own after installing. Windows key + Shift + S takes one.
- **Store logos** (optional but recommended):
  - [`assets/store/box-art-1080x1080.png`](../assets/store/box-art-1080x1080.png): 1:1 Box art
  - [`assets/store/poster-art-720x1080.png`](../assets/store/poster-art-720x1080.png): 9:16 Poster art
  - [`assets/store/app-tile-300x300.png`](../assets/store/app-tile-300x300.png): 1:1 App tile icon

---

## Listing text (copy & paste)

**Product name:** ScreenVeil

**Short description** (max 100 characters):

> A soft privacy curtain for your screen. One shortcut hides everything, beautifully.

**Description:**

> ScreenVeil is a gentle, elegant privacy curtain for Windows.
>
> Press one shortcut (Ctrl + Alt + H) and your whole screen is instantly covered by a soft frosted-glass blur of what's behind it, or by your own laptop wallpaper, so it simply looks like an empty desktop. Press it again and everything is back exactly as you left it.
>
> Need to hide just one part? Cover areas let you draw a frosted or wallpaper patch over any part of the screen, any size: a chat window, an email, a notification corner. Keep using the rest of your PC as usual while it stays hidden. Covers are locked in place, so nobody can click them away: only Ctrl + Alt + B removes one, and the next press lets you choose a new part.
>
> • Instant full-screen veil on every monitor
> • Two looks: Frosted Glass blur or your Laptop Wallpaper
> • Cover areas: hide only the parts you choose, keep working
> • Panic button: hides everything at once, even if you're mid-typing
> • Auto-Veil: covers your screen after a few idle minutes
> • Optional message and clock on the veil
> • Lives quietly in the tray, starts with Windows if you want
> • Customisable shortcuts
> • Works offline. Nothing you see on screen ever leaves your PC.
>
> Made for shared offices, coffee shops, classrooms, screen sharing and anyone who'd like a little more privacy.

**What's new in this version:**

> First Microsoft Store release: Frosted Glass and Laptop Wallpaper looks, cover areas for hiding just part of the screen, and a faster, lighter app.

**Product features** (one per line, max 20):

> Instant full-screen privacy veil with one shortcut
> Frosted-glass blur or your own wallpaper
> Cover only chosen parts of the screen while you keep working
> Panic button and Auto-Veil after idle time
> Works on every monitor
> Tray app that can start with Windows
> Fully offline, no account, no tracking

**Search terms** (max 7):

> privacy, privacy screen, hide screen, blur, boss key, screen cover, curtain

**Copyright and trademark info:** © 2026 ScreenVeil

## Notes for certification

Partner Center asks why the package uses the restricted capability **runFullTrust**. Paste:

> ScreenVeil is a classic Win32 desktop app (written in Rust) packaged as MSIX. runFullTrust is required because it shows always-on-top overlay windows across all monitors, registers global keyboard shortcuts so the user can hide the screen from any app, and shows a notification-area (tray) icon. It does not need administrator rights, collects no data, and works fully offline.
>
> How to test: launch ScreenVeil, then press Ctrl + Alt + H to show the privacy veil and press it again to hide it. Press Ctrl + Alt + B and drag a rectangle to cover part of the screen; press Ctrl + Alt + B again to remove it.

## Privacy policy

ScreenVeil reads the screen only to draw the blur, entirely on the PC, and never sends anything anywhere. Partner Center may still ask for a privacy policy link. The text is ready in [`docs/PRIVACY.md`](PRIVACY.md). It needs a **public** web address. Now that the code is open source, use the public copy: <https://github.com/SalmaGz/ScreenVeil-Download/blob/main/docs/PRIVACY.md>

## After ScreenVeil is live

- Install it from the Store on your own laptop. Smart App Control will allow it. Uninstall the old GitHub version first: Settings → Apps → ScreenVeil → Uninstall. Your settings are not carried over, because the Store version keeps its own.
- Claude updates the README's **Install** section to point to the Store link.
- **For each new version:** Claude bumps the version and CI builds a new `.msix`. You then create a new submission in Partner Center (it copies the previous one), replace the package, and submit.
