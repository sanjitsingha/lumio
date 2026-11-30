# Clippy: features

Clippy is the clipboard history built into **Lummo**. It hides at the top centre of the screen. Rest the mouse there and a dark panel drops down with everything you've copied: text, images and files. Click a copy to use it again, or drag it into another app.

**Platform:** Windows 10 and 11 only. (Lummo also runs on elementary OS, but Clippy does not.)

---

## How you open it

- Clippy has no icon, window or keyboard shortcut. It stays invisible until you need it.
- Move the mouse to the **very top edge of the screen, near the centre**, and rest it there for a moment (about 0.3 s). The panel springs down out of the screen edge, like a notch.
- Move the mouse off the panel and it closes again.
- If you only pass over that spot on the way somewhere else, it does not open.

## What it shows

- Your **last 50 copies**, newest first, in a horizontal row.
- **Text:** a few lines of each copy. All of the text goes back when you use it.
- **Images** (screenshots, pictures copied from a browser, etc.): a small preview.
- **Files** copied in File Explorer:
  - Photos, videos and PDFs show their real thumbnail.
  - Other files show their file-type icon and file name.
  - When several files were copied together, it shows the first one with a count badge (for example **3**).
- The panel grows to fit what's in it. When there are more copies than fit, the row scrolls sideways with the mouse wheel, the edges fade out, and small arrows appear.
- With nothing copied yet it says: *"Copy something and it shows up here"*.

## What you can do

- **Click a copy** to put it back on the clipboard. A brief **"✓ Copied"** appears on it, and it moves to the front. Then paste it anywhere with Ctrl+V.
- **Drag a file or image out** into any app that accepts dropped files, such as a chat, an email, a browser upload or a folder. The original is never moved; the app gets a copy.
- **Copy the same thing again** and it moves to the front instead of showing up twice.

## It shows each new copy arriving

- When you copy something (Ctrl+C), Clippy drops down by itself for about 2 seconds. The new copy rises into the row, pushing the others aside, and gives a little wiggle as it lands. Then Clippy hides again.
- If you move the mouse onto it during that time, it stays open.

## It stays out of your way

- **It never takes focus.** You keep typing in your app while Clippy is open.
- **It never blocks clicks.** While hidden, the top of the screen works exactly as before (browser tabs and so on).
- **It works over fullscreen apps** such as videos, games and presentations. It only comes up when you call it or when you copy something, never at random.

## Privacy

- **Everything stays on your PC.** There is no cloud, no account and no sync. Nothing from the clipboard is ever sent anywhere.
- **The history survives restarts.** It is saved locally in Lummo's data folder.
- **Old copies delete themselves.** By default each copy is kept for **1 day** after it was last copied. You can change this from 1 hour up to 365 days.
- **Copies that password managers mark as private are never read or saved.** Clippy follows the same rules as Windows' own clipboard history.

## Look

- A dark panel (`#1C1C1E`) with a faint white rim and rounded bottom corners. Its top edge sits flush against the top of the screen.
- It springs open with a slight bounce and closes smoothly without one.
- It is always dark, whatever the system theme.
- App icon: a purple gradient square (`#7D7AFF` to `#5856D6`) with a dark notch shape at the top and three white squares below it.

---

## Don't claim these (Clippy doesn't do them)

- Mac or Linux support
- Cloud sync, phone sync or sharing between PCs
- Searching the history, pinning or favourites, editing copies, folders or categories
- A keyboard shortcut to open it (it opens with the mouse only)
- Keeping text formatting (text comes back as plain text; images keep transparency)
- Unlimited history (it keeps the newest 50)
- A switch to turn it off

## Naming note

The app currently labels this feature **"Notch"** (in Settings → Notch). Clippy is the new name for the page.
